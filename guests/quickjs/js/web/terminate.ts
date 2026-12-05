// terminate() stops a worker that never yields and one that waits for
// messages; the process then ends.
const busy = new Worker("./spin.ts");
busy.onmessage = () => {
    busy.terminate();
    const idle = new Worker("./idle.ts");
    idle.onmessage = () => { idle.terminate(); print("terminated both"); };
};
