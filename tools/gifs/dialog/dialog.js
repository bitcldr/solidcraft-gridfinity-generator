// Draws the dialog of dialog.html from a spec that tools/gifs/dialog_frames.py builds from plugin.json,
// and lets it act the dialog out: window.dlg sets values, focuses and types in fields, opens a
// dropdown, scrolls and moves the pointer. Each call redraws at once, so a screenshot taken after
// it shows the new state.
(() => {
  const $ = (id) => document.getElementById(id);
  const CHEVRON = '<svg class="chevron" viewBox="0 0 10 10"><path d="M1.5 3.2 L5 6.8 L8.5 3.2" fill="none" stroke="#b3bac6" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const ARROW = '<svg viewBox="0 0 12 12"><path d="M2 4.2 L6 8 L10 4.2" fill="none" stroke="#c9ced6" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const TICK = '<svg viewBox="0 0 11 11"><path d="M2 5.8 L4.5 8.2 L9.2 2.6" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>';

  let spec = null;
  let values = {};
  let editing = null; // {key, text, selected}
  let menu = null; // {key, hover}
  let scrollTop = 0;
  let picked = {}; // key: what a selection field shows after a pick

  const escape = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

  function enabled(when) {
    if (!when) return true;
    if (when.all) return when.all.every(enabled);
    if (when.any) return when.any.some(enabled);
    const value = values[when.field];
    if ("eq" in when) return value === when.eq;
    if ("in" in when) return when.in.includes(value);
    return true;
  }

  // A value as the dialog shows it: a number without a step keeps one decimal at least.
  function shown(field, value) {
    if (field.kind === "choice") {
      const option = field.options.find((o) => o.const === value);
      return option ? option.title : String(value);
    }
    if (field.kind === "integer") return String(value);
    if (field.kind === "number") {
      const text = field.step || !Number.isInteger(value) ? String(value) : value.toFixed(1);
      return field.unit ? `${text} ${field.unit}` : text;
    }
    return value == null ? "" : String(value);
  }

  function fieldHtml(field) {
    const on = enabled(field.when);
    const key = escape(field.key);
    if (field.kind === "bool") {
      return `<div class="row${on ? "" : " off"}" data-key="${key}"><div class="check"><div class="tick${values[field.key] ? " on" : ""}">${values[field.key] ? TICK : ""}</div><span class="check-label">${escape(field.title)}</span></div></div>`;
    }
    let inner;
    let cls = "box";
    const focused = editing && editing.key === field.key;
    if (field.kind === "choice" || field.kind === "font") {
      cls += " choice";
      inner = `<span>${escape(shown(field, values[field.key]))}</span>${ARROW}`;
    } else if (field.kind === "selection") {
      cls += " wide";
      inner = picked[field.key] ? `<span>${escape(picked[field.key])}</span>` : "";
    } else {
      cls += field.kind === "text" ? " wide text" : " number";
      if (focused) {
        inner = editing.selected ? `<span class="sel">${escape(editing.text)}</span>` : `<span>${escape(editing.text)}</span><span class="caret"></span>`;
      } else {
        inner = `<span>${escape(shown(field, values[field.key]))}</span>`;
      }
    }
    if (focused) cls += " focus";
    return `<div class="row${on ? "" : " off"}" data-key="${key}"><div class="label">${escape(field.title)}</div><div class="${cls}">${inner}</div></div>`;
  }

  function draw() {
    let html = `<p class="about">${escape(spec.about)}</p>`;
    let section = null;
    for (const field of spec.fields) {
      if (field.section && field.section !== section) {
        section = field.section;
        html += `<div class="section">${CHEVRON}<span>${escape(section)}</span><span class="rule"></span></div>`;
      }
      html += fieldHtml(field);
    }
    // The host's own Preview checkbox ends every dialog.
    // The Parameters table has no Preview: its changes go into the design at once.
    if (!spec.table) html += `<div class="row"><div class="check"><div class="tick${spec.preview ? " on" : ""}">${spec.preview ? TICK : ""}</div><span class="check-label">Preview</span></div></div>`;
    const content = $("content");
    content.innerHTML = html;
    content.style.top = `${-scrollTop}px`;
    // A field being typed in keeps its end, with the caret, in view.
    const focused = content.querySelector(".box.focus");
    if (focused) focused.scrollLeft = focused.scrollWidth;
    drawThumb();
    drawMenu();
  }

  function drawThumb() {
    const view = $("scroll").clientHeight;
    const total = $("content").scrollHeight;
    const track = view - 12;
    const thumb = Math.max(30, (track * view) / total);
    const max = Math.max(1, total - view);
    $("thumb").style.height = `${thumb}px`;
    $("thumb").style.top = `${6 + ((track - thumb) * scrollTop) / max}px`;
    const hidden = total <= view;
    $("thumb").style.display = $("track").style.display = hidden ? "none" : "";
  }

  function row(key) {
    return document.querySelector(`.row[data-key="${CSS.escape(key)}"]`);
  }

  function rect(el) {
    const r = el.getBoundingClientRect();
    const d = $("dialog").getBoundingClientRect();
    return { x: r.left - d.left, y: r.top - d.top, w: r.width, h: r.height };
  }

  function drawMenu() {
    const old = $("menu");
    if (old) old.remove();
    if (!menu) return;
    const field = spec.fields.find((f) => f.key === menu.key);
    const box = rect(row(menu.key).querySelector(".box"));
    const el = document.createElement("div");
    el.id = "menu";
    el.innerHTML = field.options.map((o) => `<div data-item="${escape(o.const)}"${o.const === menu.hover ? ' class="hover"' : ""}>${escape(o.title)}</div>`).join("");
    el.style.left = `${box.x}px`;
    el.style.top = `${box.y + box.h + 3}px`;
    el.style.width = `${box.w}px`;
    $("dialog").appendChild(el);
    // A list that runs past the dialog's bottom opens above the field, as the app's does.
    const height = el.getBoundingClientRect().height;
    if (box.y + box.h + 3 + height > $("dialog").clientHeight - 4) el.style.top = `${box.y - height - 3}px`;
  }

  window.dlg = {
    render(newSpec) {
      spec = newSpec;
      values = { ...newSpec.values };
      const d = $("dialog");
      d.style.setProperty("--width", `${spec.width}px`);
      d.style.setProperty("--height", `${spec.height}px`);
      $("name").textContent = spec.title;
      if (spec.icon) $("icon").src = spec.icon;
      $("icon").style.display = spec.icon ? "" : "none";
      if (spec.table) $("footer").innerHTML = '<div class="button cancel close-button">Close</div>';
      editing = null;
      menu = null;
      scrollTop = 0;
      picked = {};
      draw();
      return document.fonts.ready.then(() => true);
    },
    values: () => ({ ...values }),
    set(key, value) {
      values[key] = value;
      draw();
    },
    // A selection field after a pick in the model: its value, and the text the field shows.
    pick(key, value, text) {
      values[key] = value;
      picked[key] = text;
      draw();
    },
    // Where a part is, in dialog pixels: the field's box, a checkbox's tick, a menu item, Run.
    box(key, part) {
      if (key === "#run") return rect(document.querySelector("#footer .run"));
      if (part === "item") return rect(document.querySelector(`#menu div[data-item="${CSS.escape(String(menu.item))}"]`));
      const r = row(key);
      return rect(r.querySelector(".tick") || r.querySelector(".box"));
    },
    itemBox(item) {
      return rect(document.querySelector(`#menu div[data-item="${CSS.escape(String(item))}"]`));
    },
    // The scroll offset that shows the row with some room around it, or the current one.
    scrollFor(key, room) {
      const r = row(key);
      const view = $("scroll").clientHeight;
      const max = Math.max(0, $("content").scrollHeight - view);
      const top = r.offsetTop;
      const bottom = top + r.offsetHeight;
      let to = scrollTop;
      if (top - room < scrollTop) to = top - room;
      if (bottom + room > scrollTop + view) to = bottom + room - view;
      return Math.max(0, Math.min(max, to));
    },
    scroll(y) {
      scrollTop = y;
      $("content").style.top = `${-y}px`;
      drawThumb();
      drawMenu();
    },
    edit(key, text, selected) {
      editing = { key, text, selected };
      draw();
    },
    commit(value) {
      const key = editing.key;
      editing = null;
      values[key] = value;
      draw();
    },
    openMenu(key) {
      menu = { key, hover: values[key] };
      draw();
    },
    hover(item) {
      menu.hover = item;
      drawMenu();
    },
    closeMenu() {
      menu = null;
      draw();
    },
    cursor(x, y, down) {
      const c = $("cursor");
      c.style.display = x == null ? "none" : "";
      c.style.transform = `translate(${x - 2}px, ${y - 2}px)`;
      c.classList.toggle("down", !!down);
    },
    runDown(down) {
      document.querySelector("#footer .run").classList.toggle("down", !!down);
    },
  };
})();
