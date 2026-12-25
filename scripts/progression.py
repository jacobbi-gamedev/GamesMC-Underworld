#!/usr/bin/env python3
"""Checks that everything in the content can be reached from an empty inventory. Python 3.10+, standard library only.

    python scripts/progression.py    fail if something cannot be reached, else print the shortest path to each tier

What counts as reachable, required and short is in docs/development/progression.md. The content is read by content.py
and the quests by generate_quests.py. scripts/progression.json lists the blocks that the world generator places and
what is known to be out of reach for now.
"""
from __future__ import annotations

import heapq
import sys
from pathlib import Path
from typing import NamedTuple

import content as rules
import generate_quests

DATA = Path(__file__).resolve().parent / "progression.json"
FILE = "scripts/progression.json"
ROCK = "underforge:rock"
ROCK_TAG = "data/underforge/tags/block/rock.json"

# A thing to reach is a text: the id of an item that is carried, or one of these.
CUT = "a cut face"
POWER = "power"


def standing(block: str) -> str:
    return f"{block} in place"


def hung(block: str, distance: int) -> str:
    return f"{block} on a cut face" + (f" at distance {distance}" if distance else "")


def short(text: str) -> str:
    return text.replace("underforge:", "")


class Way(NamedTuple):
    """One way to get `count` of a thing. `uses` is spent each time, `needs` must only be there."""
    file: str
    gives: str
    do: str
    count: int = 1
    ticks: int = 0
    uses: tuple[tuple[str, int], ...] = ()
    needs: tuple[str, ...] = ()

    def parts(self) -> list[str]:
        return [thing for thing, _ in self.uses] + list(self.needs)


class Step(NamedTuple):
    way: Way
    times: int


class Progression:
    """Takes content without problems, the text of progression.json and the quests by id."""

    def __init__(self, content: rules.Content, data: bytes, quests: dict[str, dict]):
        self.content, self.quests = content, quests
        self.world, self.exceptions = self.read(data)
        self.ways: dict[str, list[Way]] = {}
        for way in self.all_ways():
            self.ways.setdefault(way.gives, []).append(way)
        self.reached = self.reach()
        self.wanted = self.find_wanted()
        self.check()
        self.problems = sorted(content.problems, key=lambda p: (p.file, p.field, p.text))

    def read(self, data: bytes) -> tuple[list[str], dict[str, str]]:
        content = self.content
        content.files[FILE] = data
        value = content.load(FILE)
        f = content.ours(FILE, value) if value is not rules.BAD else None
        if not f:
            return [], {}
        listed = f.list("world", 0, float("inf"))
        world = [] if listed is rules.BAD else [(path, content.id(FILE, path, id)) for path, id in listed]
        content.ids_once(FILE, world)
        for path, id in world:
            content.refer(FILE, path, "block", id)
        exceptions = f.object("exceptions")
        found = {}
        for id, reason in exceptions.value.items() if exceptions is not rules.BAD else ():
            path = rules.join("exceptions", id)
            if type(reason) is not str or not reason.strip():
                content.bad("V3", FILE, path, "a reason is needed")
            if content.id(FILE, path, id) is not rules.BAD:
                found[id] = reason
        f.done()
        return [id for _, id in world if id is not rules.BAD], found

    def all_ways(self):
        content = self.content
        for id in self.world:
            yield Way(FILE, standing(id), "find")
        for id, block in content.block.items():
            if block["item"]:
                yield Way(block["file"], standing(id), "place", uses=((id, 1),))
        tag = content.json.get(ROCK_TAG, {}).get("values", [])
        rock = {entry.get("id") if isinstance(entry, dict) else entry for entry in tag}
        if content.rules and rock & set(self.world):
            yield Way(rules.RULES, CUT, "cut with an empty hand", ticks=content.rules["cut_bare"])
            for id, tool in content.tool.items():
                if tool["cut_ticks"]:
                    yield Way(tool["file"], CUT, f"cut with {id}", ticks=tool["cut_ticks"], needs=(id,))
        places = set()
        for source in content.source.values():
            mount, gives = source["mount"], source["gives"]
            place = standing(mount)
            if source["place"] == "face":
                distance = source["min_distance"]
                place = hung(mount, distance)
                if place not in places:
                    places.add(place)
                    # The way out is at least one cut for each block of distance.
                    yield Way(source["file"], place, "hang", uses=((mount, 1), (CUT, max(1, distance))))
            do = ("stroke " if source["work"] == "stroke" else "wait for ") + mount
            needs = place, *(id for _, id in source["needs"])
            yield Way(source["file"], gives.id, do, gives.count, source["period"], needs=needs)
        for id, maker in content.power.items():
            # A maker keeps nothing, so it works only for a block that holds power. Touching is enough to join them.
            if maker["medium"] != "power" or maker["work"] != "make":
                continue
            for store, held in content.power.items():
                if held["medium"] == "power" and held["work"] == "hold":
                    yield Way(maker["file"], POWER, f"join {id} and {store}", needs=(standing(id), standing(store)))
        for recipe in content.recipe.values():
            station, result = recipe["station"], recipe["result"]
            gives, needs, do = result.id, (), f"make at {station}"
            if station == "hand":
                do = "make in hand"
            elif station == "anchor":
                gives, do = standing(result.id), "build at the anchor"
            elif station in content.tool:
                needs = station,
            else:
                needs = (standing(station), POWER) if content.machine[station]["energy"] else (standing(station),)
            uses = tuple((stack.id, stack.count) for stack in recipe["inputs"])
            yield Way(recipe["file"], gives, do, result.count, recipe["time"], uses, needs)

    def reach(self) -> set[str]:
        """Everything that can be had, as a fixed point from nothing."""
        reached, changed = set(), True
        while changed:
            changed = False
            for thing, ways in self.ways.items():
                if thing not in reached and any(reached.issuperset(way.parts()) for way in ways):
                    reached.add(thing)
                    changed = True
        return reached

    def thing(self, id: str) -> str:
        """What a player must reach of an id: the block in place if it is never carried."""
        return standing(id) if self.content.exists("item", id) is False and id in self.content.block else id

    def find_wanted(self) -> dict[str, set[str]]:
        """Everything required, with the files that use it."""
        content = self.content
        wanted = {self.thing(id): set() for id in [*content.item, *content.block]}
        ways = [way for ways in self.ways.values() for way in ways]
        # Whoever uses a block that is carried first wants its item.
        carried = {way.gives: way.uses[0][0] for way in ways if way.do in ("place", "hang")}
        for way in ways:
            for part in way.parts() if way.do != "place" else ():
                wanted.setdefault(carried.get(part, part), set()).add(way.file)
        for id, quest in self.quests.items():
            wanted.setdefault(generate_quests.EVENTS[quest["event"]], set()).add(self.quest_file(id))
        return wanted

    def quest_file(self, id: str) -> str:
        return f"{rules.QUESTS}{short(id)}.json"

    def check(self):
        content = self.content
        ids = {self.thing(id): id for id in [*content.item, *content.block, *self.exceptions]}
        for thing, users in sorted(self.wanted.items()):
            id = ids.get(thing, thing)
            if thing in self.reached or id in self.exceptions:
                continue
            record = content.item.get(id) or content.block.get(id)
            file = record["file"] if record else ROCK_TAG if thing == CUT else min(users)
            used = f" (used by {', '.join(sorted(users))})" if users else ""
            content.bad("reach", file, "", f"{thing} cannot be reached from the start{used}: {self.why(thing)}")
        for id in self.exceptions:
            path = rules.join("exceptions", id)
            if self.thing(id) not in self.wanted:
                content.bad("reach", FILE, path, "outdated: nothing defines or uses it; remove the line")
            elif self.thing(id) in self.reached:
                content.bad("reach", FILE, path, "outdated: it can be reached now; remove the line")

    def why(self, thing: str) -> str:
        if thing == CUT:
            return f"no block of the tag {ROCK} is in the world list of {FILE}"
        if thing == POWER and thing not in self.ways:
            return "nothing makes and holds power"
        if thing not in self.ways:
            return f"no recipe or source gives it, and the world list of {FILE} does not have it"
        return "; ".join(f"{way.file} needs {', '.join(p for p in way.parts() if p not in self.reached)}"
                         for way in self.ways[thing])

    # The shortest path. A plan gets each thing in one way only.

    def plan(self, goal: str, chosen: dict[str, Way]) -> tuple[int, str | None, list[Step]] | None:
        """The ticks of a plan, an open choice if there is one, and the steps. While a choice is open the ticks are a
        lower limit. None if something would be needed to get itself."""
        order, state, opened = [], {}, []

        def visit(thing):
            if thing in state:
                return state[thing]
            state[thing] = False
            if thing not in chosen:
                usable = self.usable(thing)
                if len(usable) == 1:
                    chosen[thing] = usable[0]
                else:
                    opened.append(thing)
            if thing in chosen and not all([visit(part) for part in chosen[thing].parts()]):
                return False
            state[thing] = True
            order.append(thing)
            return True

        if not visit(goal):
            return None
        spent, kept, ticks, steps = {goal: 1}, set(), 0, []
        for thing in reversed(order):  # each thing after all that use it, so its amount is known
            amount = spent.get(thing, 0) + (thing in kept)
            way = chosen.get(thing)
            if not way:
                ticks += min(-(-amount // w.count) * w.ticks for w in self.usable(thing))
                continue
            times = -(-amount // way.count)
            ticks += times * way.ticks
            steps.append(Step(way, times))
            kept.update(way.needs)
            for part, count in way.uses:
                spent[part] = spent.get(part, 0) + times * count
        return ticks, opened[0] if opened else None, steps[::-1]

    def usable(self, thing: str) -> list[Way]:
        return [way for way in self.ways[thing] if self.reached.issuperset(way.parts())]

    def shortest(self, goal: str) -> tuple[int, list[Step]]:
        """The plan with the fewest ticks, for something reachable. The plan with the lowest limit is always extended
        first, so the first complete one is the shortest."""
        queue = []

        def add(picks, chosen):
            plan = self.plan(goal, chosen)
            if plan:
                ticks, choice, steps = plan
                # `picks` differ for each entry, so equal ticks are ordered the same way every time.
                heapq.heappush(queue, (ticks, picks, choice, steps, chosen))

        add((), {})
        while True:  # something reachable always has a plan
            ticks, picks, choice, steps, chosen = heapq.heappop(queue)
            if choice is None:
                return ticks, steps
            for i, way in enumerate(self.usable(choice)):
                add((*picks, i), {**chosen, choice: way})

    # The report

    def report(self) -> str:
        content = self.content
        tiers = content.tiers()
        made = [self.thing(id) for id in [*content.item, *content.block] if id in tiers]
        paths = {}
        for thing in made:
            if thing in self.reached and not any(way.do == "find" for way in self.ways[thing]):
                paths[thing] = self.shortest(thing)
        tier = {self.thing(id): n for id, n in tiers.items()}
        ranked = sorted(paths, key=lambda thing: (tier[thing], paths[thing][0], thing))
        names = content.json.get(rules.LANG, {})
        lines = ["# Progression", "",
                 "Everything required can be reached from an empty inventory, except what is listed at the end.",
                 "Times are game seconds for one player who does one thing after another."]
        for n in range(4):
            name = names.get(f"tier.underforge.{n}")
            lines += ["", f"## Tier {n}" + (f": {name}" if name else ""), ""]
            first = next((thing for thing in ranked if tier[thing] == n), None)
            if first is None:
                lines.append("Nothing of this tier can be reached yet.")
                continue
            ticks, steps = paths[first]
            lines += [f"Shortest path: {short(first)}, {seconds(ticks)} s.", "",
                      "| Step | Times | Gives | Seconds |", "| --- | ---: | --- | ---: |"]
            for way, times in steps:
                if way.do != "find":
                    lines.append(f"| {short(way.do)} | {times} | {times * way.count} {short(way.gives)} | "
                                 f"{seconds(times * way.ticks)} |")
        lines += ["", "## Everything that can be made", "", "| Thing | Tier | Seconds |", "| --- | ---: | ---: |"]
        lines += [f"| {short(thing)} | {tier[thing]} | {seconds(paths[thing][0])} |" for thing in ranked]
        lines += ["", "## Out of reach for now", ""]
        for id, reason in sorted(self.exceptions.items()):
            users = ", ".join(sorted(self.wanted[self.thing(id)])) or "nothing"
            lines.append(f"- {short(id)}: {reason} Used by: {users}.")
        lines += [f"- quest {short(id)}: cannot be completed." for id in sorted(self.quests.keys() - self.completed())]
        if lines[-1] == "":
            lines.append("Nothing.")
        return "\n".join(lines)

    def completed(self) -> set[str]:
        done, changed = set(), True
        while changed:
            more = {id for id, quest in self.quests.items()
                    if done.issuperset(quest["requires"]) and generate_quests.EVENTS[quest["event"]] in self.reached}
            done, changed = more, more != done
        return done


def seconds(ticks: int) -> str:
    return f"{ticks / 20:.1f}".removesuffix(".0")


def main() -> int:
    # The rules first: this check relies on every reference being valid.
    content = rules.Content(rules.read_files(rules.CONTENT))
    if content.problems:
        print(*content.problems, "fix the content first; see: python scripts/content.py check", sep="\n", file=sys.stderr)
        return 1
    try:
        quests = generate_quests.load(generate_quests.SOURCE)
        progression = Progression(content, DATA.read_bytes(), quests)
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    if progression.problems:
        print(*progression.problems, sep="\n", file=sys.stderr)
        print(f"progression has errors: {len(progression.problems)}", file=sys.stderr)
        return 1
    print(progression.report())
    return 0


if __name__ == "__main__":
    sys.exit(main())
