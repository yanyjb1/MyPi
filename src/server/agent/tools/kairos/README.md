# kairos

Holds a long command or a text note until a later time: a call starts a job and returns at once, and a finished job wakes the session, so slow work never holds a round open. It owns admission of a command and the shape of a task, never the run itself.

## 1. Design intent

1. **Long work leaves the round.** A job is started and forgotten until its wake; the model's turn is never held open by a slow command.
2. **Admission happens once.** A command is admitted before its job exists, so a blocked command never starts later through the clock.
3. **One completion per job.** A command finishing, a child submitting and a clock arriving are the same event to the caller: one receipt, one wake.
4. **The loop owns the run.** A starting call only writes a job spec and hands it to the session's host; the scheduler, the pool and the wakes are the loop's business.
5. **The service is lazy.** A session that never runs a job keeps no scheduler and no output folder.

## 2. Boundaries

1. A starting call answers one receipt per task, and one task's failure never stops the ones after it.
2. A query call takes no tasks and answers one value the caller reads.
3. A text task has no completion of its own, so it only becomes due on the clock.

## 3. Deliberately not done

- No tool creates a job itself; it hands over a spec and the loop owns the run.
- A command is never re-checked at wake time, because it was admitted when the job was built.

## 4. Known limitations

1. A `kairos` call in a sub-session fails at call time, because a child has no job service and the roster does not screen for it.
