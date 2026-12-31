// Runs inside of the page. Its source is sent there, so it can use nothing from outside of itself.

export function inside(roles) {
  const tidy = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const shorten = (text) => (text.length > 60 ? `${text.slice(0, 57)}...` : text);

  const roleOf = (element) => {
    const role = element.getAttribute("role");
    if (role) return role;
    return Object.keys(roles).find((role) => roles[role] && element.matches(roles[role]));
  };

  const labelOf = (element) => {
    const ids = element.getAttribute("aria-labelledby")?.split(/\s+/) ?? [];
    const others = ids.map((id) => document.getElementById(id)?.textContent);
    const labels = [...(element.labels ?? [])].map((label) => label.textContent);
    const label = element.getAttribute("aria-label") ?? (ids.length ? others.join(" ") : labels.join(" "));
    return tidy(label || element.getAttribute("placeholder") || element.getAttribute("alt") || element.title);
  };

  const nameOf = (element) => labelOf(element) || tidy(element.textContent);

  const describe = (element) => {
    const role = roleOf(element);
    if (role) return `${role} ${JSON.stringify(shorten(nameOf(element)))}`;
    const text = tidy(element.textContent);
    return text ? JSON.stringify(shorten(text)) : `<${element.localName} class="${element.className}">`;
  };

  /** Whether the user can see it, perhaps after scrolling. Something beside the screen is not there. */
  const isShown = (element) => {
    if (!element.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
    if (element.closest("[inert]")) return false;
    const { left, right, width, height } = element.getBoundingClientRect();
    if (width === 0 || height === 0) return false;
    if (right > 0 && left < innerWidth) return true;
    for (let one = element.parentElement; one; one = one.parentElement) {
      if (one.scrollWidth <= one.clientWidth || !/auto|scroll/.test(getComputedStyle(one).overflowX)) continue;
      const place = one.getBoundingClientRect();
      return place.right > 0 && place.left < innerWidth;
    }
    return false;
  };

  const isOnScreen = (element) => {
    const { left, right, top, bottom } = element.getBoundingClientRect();
    return right > 0 && left < innerWidth && bottom > 0 && top < innerHeight;
  };

  const withText = (elements, wanted, textsOf) => {
    const text = tidy(wanted);
    const small = text.toLowerCase();
    const equal = elements.filter((element) => textsOf(element).includes(text));
    if (equal.length > 0) return equal;
    return elements.filter((element) => textsOf(element).some((one) => one.toLowerCase().includes(small)));
  };

  /** All that fit, those on the screen first. */
  const find = ({ text, role, css }) => {
    let found;
    if (css !== undefined) {
      found = [...document.querySelectorAll(css)].filter(isShown);
    } else if (role !== undefined) {
      const selector = [`[role="${role}"]`, roles[role]].filter(Boolean).join(", ");
      found = [...document.querySelectorAll(selector)].filter((one) => roleOf(one) === role && isShown(one));
      if (text !== undefined) found = withText(found, text, (one) => [labelOf(one), tidy(one.textContent)]);
    } else {
      const all = [...document.body.querySelectorAll("*")].filter((one) => !one.matches("script, style"));
      const small = tidy(text).toLowerCase();
      const may = all.filter((one) => `${labelOf(one)}\n${tidy(one.textContent)}`.toLowerCase().includes(small));
      found = withText(may.filter(isShown), text, (one) => [labelOf(one), tidy(one.textContent)]);
      // Only the innermost.
      found = found.filter((one) => !found.some((other) => other !== one && one.contains(other)));
    }
    return [...found.filter(isOnScreen), ...found.filter((one) => !isOnScreen(one))];
  };

  /** What is on the screen of an element. */
  const placeOf = (element) => {
    const rect = element.getBoundingClientRect();
    const [left, top] = [Math.max(0, rect.left), Math.max(0, rect.top)];
    const [right, bottom] = [Math.min(innerWidth, rect.right), Math.min(innerHeight, rect.bottom)];
    if (right <= left || bottom <= top) return undefined;
    return { x: left, y: top, width: right - left, height: bottom - top };
  };

  /** What is above the middle of an element, if that is not the element itself. */
  const coverOf = (element) => {
    const place = placeOf(element);
    if (!place) return element;
    const hit = document.elementFromPoint(place.x + place.width / 2, place.y + place.height / 2);
    return !hit || element.contains(hit) || hit.contains(element) ? undefined : hit;
  };

  const scrollerOf = (from, isSideways) => {
    for (let one = from; one; one = one.parentElement) {
      const style = getComputedStyle(one);
      const [length, seen, overflow] = isSideways
        ? [one.scrollWidth, one.clientWidth, style.overflowX]
        : [one.scrollHeight, one.clientHeight, style.overflowY];
      if (length > seen && /auto|scroll/.test(overflow)) return one;
    }
    return document.scrollingElement;
  };

  return {
    count: (wanted) => find(wanted).length,

    /** Where to touch or draw it. */
    place: (wanted, mayScroll = true) => {
      const element = find(wanted)[(wanted.nth ?? 1) - 1];
      if (!element) return undefined;
      if (mayScroll && coverOf(element)) element.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
      const cover = coverOf(element);
      const above = cover === element ? "it is outside of the screen" : cover && `${describe(cover)} is above it`;
      return { ...placeOf(element), above, name: describe(element) };
    },

    scrollTo: (wanted) => {
      const element = find(wanted)[(wanted.nth ?? 1) - 1];
      element?.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
      return !!element;
    },

    scroll: (wanted, direction, distance) => {
      const isSideways = direction === "left" || direction === "right";
      const from = wanted ? find(wanted)[(wanted.nth ?? 1) - 1] : document.elementFromPoint(innerWidth / 2, innerHeight / 2);
      if (!from) return "it was not found";
      const scroller = scrollerOf(from, isSideways);
      const at = () => (isSideways ? scroller.scrollLeft : scroller.scrollTop);
      const before = at();
      const way = direction === "left" || direction === "up" ? -distance : distance;
      scroller.scrollBy({ [isSideways ? "left" : "top"]: way, behavior: "instant" });
      return at() === before ? "nothing can be scrolled there any further" : undefined;
    },

    hasField: () => !!document.activeElement?.matches("textarea, input, [contenteditable]"),

    measure: (wanted, properties) => {
      const found = find(wanted);
      const chosen = wanted.nth ? found.slice(wanted.nth - 1, wanted.nth) : found.slice(0, 10);
      const round = (number) => Math.round(number * 100) / 100;
      const measured = chosen.map((element) => {
        const { x, y, width, height } = element.getBoundingClientRect();
        const style = getComputedStyle(element);
        return {
          name: describe(element),
          place: [x, y, width, height].map(round),
          styles: properties.map((name) => `${name}: ${style.getPropertyValue(name) || "(unknown)"}`),
        };
      });
      return { measured, count: found.length };
    },

    list: () => {
      const wanted = ["button", "link", "tab", "heading", "textbox", "checkbox", "radio", "dialog"];
      const all = [...document.body.querySelectorAll("*")].filter((one) => wanted.includes(roleOf(one)));
      return all.filter((one) => isShown(one) && isOnScreen(one) && !coverOf(one)).map(describe);
    },

    /** Waits until nothing has moved for `quiet` ms, except what always moves. Not forever. */
    settle: async (quiet) => {
      const begin = performance.now();
      let since = begin;
      let before;
      while (performance.now() - begin < 4000) {
        const running = document.getAnimations().filter((one) => one.playState === "running");
        const isEndless = (one) => one.effect?.getComputedTiming().endTime === Infinity;
        const always = new Set(running.filter(isEndless).map((one) => one.effect.target));
        const places = [];
        const visit = (element) => {
          if (always.has(element)) return;
          const { x, y, width, height } = element.getBoundingClientRect();
          places.push(x, y, width, height);
          for (const child of element.children) visit(child);
        };
        visit(document.body);
        const now = places.join();
        if (now !== before || running.some((one) => !isEndless(one)) || document.readyState !== "complete") since = performance.now();
        before = now;
        if (performance.now() - since >= quiet) return;
        // A frame may never come if nothing is drawn.
        await new Promise((done) => {
          requestAnimationFrame(done);
          setTimeout(done, 50);
        });
      }
    },
  };
}
