onmessage = (e: MessageEvent<number>) => {
    throw new RangeError(`no ${e.data}`);
};
