"""In-memory task list."""

from __future__ import annotations

from dataclasses import dataclass, field
from itertools import count


@dataclass
class Task:
    """One user task."""

    id: int
    text: str
    status: str = "open"


@dataclass
class TaskList:
    """Simple task list the planner can update."""

    _ids: count = field(default_factory=lambda: count(1))
    tasks: list[Task] = field(default_factory=list)

    def add(self, text: str) -> Task:
        task = Task(id=next(self._ids), text=text)
        self.tasks.append(task)
        return task

    def done(self, task_id: int) -> None:
        for task in self.tasks:
            if task.id == task_id:
                task.status = "done"

    def open_tasks(self) -> list[Task]:
        return [task for task in self.tasks if task.status == "open"]
