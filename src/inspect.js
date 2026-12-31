// Run once in an isolated world. Never return text, field values or page data.
(() => {
    if (document.readyState !== "complete" || !document.hidden ||
        document.contentType !== "text/html" || document.designMode !== "off" || history.state !== null ||
        sessionStorage.length !== 0 || window.name !== "" ||
        navigator.userActivation?.hasBeenActive !== false || navigator.serviceWorker?.controller ||
        document.pictureInPictureElement || document.fullscreenElement ||
        document.querySelector("form,input,textarea,select,[contenteditable],[role=textbox],audio,video,canvas,iframe,frame,object,embed,[download],dialog[open]")) {
        return null;
    }
    // Custom elements and shadow trees may contain editors or media.
    for (const node of document.querySelectorAll("*")) {
        if (node.localName.includes("-") || node.shadowRoot || node.hasAttribute("is")) return null;
    }
    return [Math.round(scrollX), Math.round(scrollY)];
})()
