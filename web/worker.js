// A fresh worker handles each comparison. Terminating it drops both inputs.
self.onmessage = async ({data}) => {
  try {
    const bytes = Uint8Array.from(atob("{{wasm}}"), ch => ch.charCodeAt(0));
    const {instance} = await WebAssembly.instantiate(bytes, {});
    const engine = instance.exports;
    const encode = new TextEncoder();
    const left = encode.encode(data.reference);
    const right = encode.encode(data.captions);
    if (left.length > 2 ** 21 || right.length > 2 ** 21) throw Error("Each input must be at most 2 MiB.");
    const size = left.length + right.length;
    const ptr = engine.prepare(size);
    if (!ptr) throw Error("Provide a script and a caption track.");
    const input = new Uint8Array(engine.memory.buffer, ptr, size);
    input.set(left);
    input.set(right, left.length);
    const length = engine.analyze(left.length);
    // The engine may have grown WebAssembly memory. Always bind a fresh view.
    const result = new Uint8Array(engine.memory.buffer, engine.output_ptr(), length);
    const report=JSON.parse(new TextDecoder().decode(result));
    if (!report.error && self.crypto?.subtle) {
      const hash=async input=>{
        const digest=await self.crypto.subtle.digest("SHA-256",input);
        return Array.from(new Uint8Array(digest),b=>b.toString(16).padStart(2,"0")).join("");
      };
      // Bind saved decisions to the entire input pair, including text that
      // was outside every excerpt. Never send input text to a remote service.
      const [script,captions]=await Promise.all([hash(left),hash(right)]);
      report.input_sha256={script,captions};
    }
    self.postMessage(report);
  } catch (error) {
    self.postMessage({error: error.message || "The browser could not start the comparison."});
  }
};
