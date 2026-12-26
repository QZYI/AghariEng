const Web = (() => {
  const Method = enumOf(["GET","HEAD","POST","PUT","PATCH","DELETE"]);
  const ResponseType = enumOf(["Text","Json","Bytes"]);
  const SocketState = enumOf(["Connecting","Open","Closing","Closed"]);
  const ErrorKind = enumOf(["Network","Cancelled","State"]);
  class WebError extends Error {
    constructor(message, kind = ErrorKind.Network) {
      super(message);
      this.name = "WebError";
      this.kind = kind;
    }
  }
  let serial = 0;
  const jobs = new Map();
  function submit(...args) {
    try { __web(JSON.stringify(args)); }
    catch (error) { throw new WebError(error.message); }
  }
  function register(job) {
    jobs.set(job.id, job);
    job.off = trackCleanup(() => {
      if (!jobs.delete(job.id)) return;
      submit("cancel", job.id);
      if (job.socket) {
        job.socket._state = SocketState.Closed;
        job.socket._release();
      } else job.reject(new WebError("Request cancelled", ErrorKind.Cancelled));
    }, networkCleanups);
  }
  function Request(url, options = {}) {
    return new Promise((resolve,reject) => {
      const id = ++serial;
      submit("request", id, url, options);
      register({id, owner:activeOwner, resolve, reject, responseType:options.responseType});
    });
  }
  class Socket {
    constructor(url) {
      this._id = ++serial;
      this._state = SocketState.Connecting;
      this._handlers = {open:new Set(),message:new Set(),error:new Set(),close:new Set()};
      submit("socket", this._id, url);
      register({id:this._id, owner:activeOwner, socket:this});
    }
    get State() { return this._state; }
    _on(kind, fn) {
      if (typeof fn !== "function") throw TypeError("Expected callback");
      if (this.State === SocketState.Closed) return () => {};
      const set = this._handlers[kind];
      const handler = {fn, owner:activeOwner};
      set.add(handler);
      handler.off = trackCleanup(() => set.delete(handler), networkCleanups);
      return handler.off;
    }
    _release(survives = () => false) {
      for (const set of Object.values(this._handlers))
        for (const handler of set) if (!survives(handler.owner)) handler.off();
    }
    OnOpen(fn) { return this._on("open", fn); }
    OnMessage(fn) { return this._on("message", fn); }
    OnError(fn) { return this._on("error", fn); }
    OnClose(fn) { return this._on("close", fn); }
    Send(data) {
      if (this.State !== SocketState.Open) throw new WebError("Socket is not open", ErrorKind.State);
      if (typeof data !== "string" && !(data instanceof Uint8Array)) throw TypeError("Expected text or Uint8Array");
      submit("send", this._id, typeof data === "string" ? data : Array.from(data));
    }
    Close(code = 1000, reason = "") {
      if (this.State === SocketState.Closing || this.State === SocketState.Closed) return;
      submit("close", this._id, code, reason);
      this._state = SocketState.Closing;
    }
  }
  function __dispatch(events) {
    for (const [id,[kind,value,reason]] of events) {
      const job = jobs.get(id);
      if (!job) continue;
      const s = job.socket, previous = activeOwner;
      activeOwner = job.owner;
      try {
        if (kind !== "open" && kind !== "message") {
          jobs.delete(id);
          job.off();
        }
        if (!s) {
          if (kind === "error") job.reject(new WebError(value));
          else {
            if (job.responseType === ResponseType.Bytes) value.data = Uint8Array.from(value.data);
            job.resolve(value);
          }
          continue;
        }
        const fire = (key,...args) => {
          const set = s._handlers[key];
          for (const handler of [...set]) {
            if (!set.has(handler)) continue;
            activeOwner = handler.owner;
            dispatch(handler.fn,...args);
          }
        };
        if (kind === "open" && s.State === SocketState.Connecting) {
          s._state = SocketState.Open;
          fire("open");
        } else if (kind === "message") {
          fire("message", Array.isArray(value) ? Uint8Array.from(value) : value);
        } else if (kind === "error" || kind === "close") {
          s._state = SocketState.Closed;
          if (kind === "error") fire("error",new WebError(value));
          fire("close", kind === "error" ? 1006 : value, reason ?? "");
          s._release();
        }
      } finally { activeOwner = previous; }
    }
  }
  function __sceneUnload(survives) {
    for (const job of jobs.values()) {
      if (!survives(job.owner)) job.off();
      else job.socket?._release(survives);
    }
  }
  return Object.freeze({Method,ResponseType,SocketState,ErrorKind,WebError,Request,Socket,
    OpenURL:url=>submit("open",0,url), __dispatch,__sceneUnload});
})();
