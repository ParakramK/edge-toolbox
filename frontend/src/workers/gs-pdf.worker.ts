import loadWASM from "@okathira/ghostpdl-wasm";

type Message = { bytes: Uint8Array; level: "low" | "recommended" | "maximum" };

const presets: Record<Message["level"], string> = {
  low: "/prepress",
  recommended: "/printer",
  maximum: "/ebook",
};

self.onmessage = async (event: MessageEvent<Message>) => {
  const { bytes, level } = event.data;
  const input = `in-${Date.now()}.pdf`;
  const output = `out-${Date.now()}.pdf`;
  let Module: Awaited<ReturnType<typeof loadWASM>> | null = null;
  try {
    const wasmUrl = new URL("@okathira/ghostpdl-wasm/gs.wasm", import.meta.url).href;
    Module = await loadWASM({ locateFile: () => wasmUrl });
    Module.FS.writeFile(input, bytes);
    try {
      Module.callMain([
        "-sDEVICE=pdfwrite",
        `-dPDFSETTINGS=${presets[level]}`,
        "-dNOPAUSE",
        "-dBATCH",
        `-sOutputFile=${output}`,
        input,
      ]);
    } catch {}
    const result = Module.FS.readFile(output, { encoding: "binary" });
    self.postMessage({ ok: true, bytes: new Uint8Array(result) });
  } catch (err: any) {
    self.postMessage({ ok: false, error: String(err?.message ?? err) });
  } finally {
    if (Module) {
      for (const name of [input, output]) {
        try { Module.FS.unlink(name); } catch {}
      }
    }
  }
};
