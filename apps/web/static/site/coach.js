// Only use an already installed model. No data leaves the browser via this script.
document.addEventListener("click", async event => {
  const button = event.target.closest("[data-coach=local]");
  if (!button || button.disabled) return;
  const box = button.closest("details");
  const output = box.querySelector("output");
  const question = box.querySelector("textarea").value.trim();
  if (!question) { output.textContent = "Tulis pertanyaan dulu."; return; }
  const context = box.querySelector("input").checked
    ? box.closest(".owners").querySelector("[data-summary]").textContent : "";
  let session;
  button.disabled = true;
  try {
    output.textContent = "Memeriksa model di browser…";
    const model = globalThis.LanguageModel;
    if (!model || await model.availability() !== "available") {
      output.textContent = "Model lokal belum tersedia. Gunakan Hubungkan AI untuk mengakses asisten eksternal.";
      return;
    }
    session = await model.create();
    output.textContent = "Menyiapkan saran…";
    const answer = await session.prompt("Bantu pemilik UMKM dalam bahasa Indonesia. Berikan dua langkah praktis. Jangan mengarang data. Laporan seluruh periode: "+(context||"tidak disertakan")+". Pertanyaan: "+question);
    output.textContent = "Saran AI lokal · Periksa sebelum diterapkan.\n"+answer;
  } catch {
    output.textContent = "Model lokal gagal menjawab. Coba lagi atau gunakan Hubungkan AI.";
  } finally {
    session?.destroy();
    button.disabled = false;
  }
});

async function scanCode(input) {
  if (!globalThis.BarcodeDetector || !navigator.mediaDevices?.getUserMedia) {
    input.focus();
    return alert("Pemindai kamera belum tersedia. Ketik kode atau gunakan scanner lalu tekan Enter.");
  }
  const dialog = document.createElement("dialog");
  dialog.className = "scan-dialog";
  const video = document.createElement("video");
  video.playsInline = true;
  video.muted = true;
  const close = document.createElement("button");
  close.textContent = "Tutup kamera";
  close.onclick = () => dialog.close();
  dialog.append("Arahkan kamera ke barcode", video, close);
  document.body.append(dialog);
  dialog.showModal();
  let stream;
  const stop = () => stream?.getTracks().forEach(track => track.stop());
  dialog.onclose = () => { stop(); dialog.remove(); };
  try {
    const detector = new BarcodeDetector();
    stream = await navigator.mediaDevices.getUserMedia({video:{facingMode:{ideal:"environment"}}});
    if (!dialog.open) return;
    video.srcObject = stream;
    await video.play();
    while (dialog.open && input.isConnected && !document.hidden) {
      const [hit] = await detector.detect(video);
      if (hit?.rawValue && dialog.open && input.isConnected) {
        input.value = hit.rawValue;
        input.dispatchEvent(new Event("input", {bubbles:true}));
        input.dispatchEvent(new KeyboardEvent("keydown", {key:"Enter",bubbles:true}));
        break;
      }
      await new Promise(resolve=>setTimeout(resolve,200));
    }
  } catch {
    if (dialog.open) alert("Kamera tidak dapat membaca barcode. Gunakan pencarian manual.");
  } finally {
    stop();
    dialog.close();
  }
}

document.addEventListener("click",async event=>{
  const button=event.target.closest("button[data-copy],button[data-share],button[data-scan]");
  if (!button) return;
  if (button.dataset.scan) return scanCode(button.parentElement.querySelector("input"));
  const box=button.closest("details");
  const receipt=document.getElementById("newsystem-pos-printable-receipt");
  const text=button.dataset.share ? receipt?.innerText : box.querySelector("textarea").value+
    (box.querySelector("input").checked ? "\n"+box.closest(".owners").querySelector("[data-summary]").textContent : "");
  if (!text?.trim()) return;
  try {
    if (button.dataset.share && navigator.share) return await navigator.share({text});
    await navigator.clipboard.writeText(text);
    if (box) box.querySelector("output").textContent="Pertanyaan disalin. Tempel ke asisten AI pilihan Anda.";
    else alert("Struk sudah disalin. Tempel ke WhatsApp untuk membagikannya.");
  } catch(e) {
    if (e.name!=="AbortError") alert("Berbagi gagal. Coba salin teks secara manual.");
  }
});
