// node_modules/preact/dist/preact.mjs
var n;
var t;
var r;
var i;
var f;
var u;
var o;
var e;
var l;
var c;
var a;
var s;
var h = /* @__PURE__ */ Symbol.for("pv");
var p = {};
var y = [];
var v = /^m(i|n|o|s|text|space)$/;
var w = Array.isArray;
var d = y.slice;
var _ = Object.assign;
function g(n2) {
  n2 && n2.parentNode && n2.remove();
}
function m(r3, i3, f4, u3, o4) {
  var e3 = { type: r3, props: i3, key: f4, ref: u3, __k: null, __: null, __b: 0, __e: null, __c: null, constructor: h, __v: o4 || ++t, __i: -1, __u: 0 };
  return !o4 && n.vnode && n.vnode(e3), e3;
}
function $(n2) {
  return n2.children;
}
function x(n2, t3) {
  this.props = n2, this.context = t3, this.__g = 0;
}
function S(n2, t3) {
  if (null != t3) {
    for (var r3; t3 < n2.__k.length; t3++) if ((r3 = n2.__k[t3]) && r3.__e) return r3.__e;
    if ("function" != typeof n2.type || n2.props.__P) return null;
  }
  return n2.__ && S(n2.__, n2.__i + 1);
}
function C(t3) {
  (8 & t3.__g || (t3.__g |= 8, i.push(t3), u++)) && f == n.debounceRendering || ((f = n.debounceRendering) || queueMicrotask)(j);
}
function j() {
  try {
    for (var t3, r3, e3, l3, c3, a4, s3, p3 = 1; i.length; ) if (n.__k && n.__k(), i.length > p3 && i.sort(o), t3 = i.shift(), p3 = i.length, t3 && 8 & t3.__g && (c3 = t3.__P) && (l3 = (r3 = t3.__v).__e, a4 = [], s3 = [], (e3 = _({ constructor: h }, r3)).__v = r3.__v + 1, n.vnode && n.vnode(e3), N(c3, e3, r3, t3.__n, c3.namespaceURI, 32 & r3.__u ? [l3] : null, a4, l3 || S(r3), 32 & r3.__u, s3), e3.__v = r3.__v, e3.__.__k[e3.__i] = e3, B(a4, e3, s3), r3.__ = r3.__e = null, e3.__e != l3)) for (; (e3 = e3.__) && e3.__c && !e3.props.__P; ) e3.__e = null, e3.__k.some(function(n2) {
      return n2 && (e3.__e = n2.__e);
    });
  } finally {
    (u = i.length) && (f || queueMicrotask)(j);
  }
}
function L(n2, t3, r3, i3, f4, u3, o4, e3, l3, c3, a4) {
  var s3, h3, v3, d2, _3, g3, k2, b = i3.__k || y;
  for (w(t3) || (t3 = [t3]), l3 = H(r3, t3, b, l3, g3 = t3.length), s3 = 0; s3 < g3; s3++) null != (v3 = r3.__k[s3]) && (h3 = ~v3.__i && b[v3.__i] || p, v3.__i = s3, k2 = N(n2, v3, h3, f4, u3, o4, e3, l3, c3, a4), d2 = v3.__e, (h3.ref != v3.ref || 8 & h3.__u) && (h3.ref && E(h3.ref, null, v3, h3), v3.ref && a4.push(v3.ref, v3.__c || d2, v3)), _3 = _3 || d2, !(4 & v3.__u) || v3.__v && l3 && l3 == h3.__e && "function" == typeof v3.type ? "function" == typeof v3.type && void 0 !== k2 ? l3 = k2 : d2 && (l3 = d2.nextSibling) : l3 = I(v3, l3, n2, !h3.__v), h3.__ && (h3.__ = h3.__e = null), v3.__u &= -21);
  return r3.__e = _3, l3;
}
function H(n2, t3, r3, i3, f4) {
  var u3, o4, e3, l3, c3, a4, s3, p3, y3, v3 = r3.length, d2 = v3, _3 = 0, g3 = 0, k2 = n2.__k = Array(f4);
  for (u3 = 0; u3 < f4; u3++) null != (o4 = t3[u3]) && "boolean" != typeof o4 && "function" != typeof o4 ? ("object" != typeof o4 || o4.constructor === String ? o4 = k2[u3] = m(null, o4) : w(o4) ? o4 = k2[u3] = m($, { children: o4 }) : o4.constructor === h && o4.__b ? o4 = k2[u3] = m(o4.type, o4.props, o4.key, o4.ref, o4.__v) : k2[u3] = o4, l3 = u3 + _3, o4.__ = n2, o4.__b = n2.__b + 1, e3 = null, ~(c3 = o4.__i = A(o4, r3, l3, d2)) && (d2--, (e3 = r3[c3]) && (e3.__u |= 2)), e3 && e3.__v ? (o4.__u |= 16, c3 == l3 - 1 ? _3-- : c3 == l3 + 1 ? _3++ : c3 != l3 && (c3 > l3 ? _3-- : _3++, g3 = 1)) : (~c3 || (f4 > v3 ? _3-- : f4 < v3 && _3++), "function" != typeof o4.type && (o4.__u |= 4))) : k2[u3] = null;
  if (g3) {
    for (a4 = [], s3 = [], u3 = 0; u3 < f4; u3++) if ((o4 = k2[u3]) && 16 & o4.__u) {
      for (_3 = 0, p3 = a4.length; _3 < p3; ) a4[y3 = _3 + p3 >> 1] < o4.__i ? _3 = y3 + 1 : p3 = y3;
      a4[_3] = o4.__i, s3[u3] = _3 + 1;
    }
    for (_3 = a4.length; u3--; ) s3[u3] && (s3[u3] == _3 ? _3-- : k2[u3].__u |= 4);
  }
  if (d2) for (u3 = 0; u3 < v3; u3++) !(e3 = r3[u3]) || 2 & e3.__u || (e3.__e == i3 && (i3 = S(e3)), F(e3, e3));
  return i3;
}
function I(n2, t3, r3, i3) {
  var f4, u3, o4, e3, l3;
  if ("function" == typeof n2.type) {
    if (n2.props.__P) return t3;
    if (f4 = n2.__k) for (u3 = 0; u3 < f4.length; u3++) (o4 = f4[u3]) && (o4.__ = n2, t3 = I(o4, t3, r3, false));
    return t3;
  }
  for (t3 && !t3.parentNode && (t3 = S(n2)) && !t3.parentNode && (t3 = null), e3 = n2.__e, l3 = t3; l3 && 8 == l3.nodeType; ) l3 = l3.nextSibling;
  for (e3 != l3 && (!i3 && r3.moveBefore && e3.parentNode ? r3.moveBefore(e3, t3) : r3.insertBefore(e3, t3 || null)), t3 = e3; (t3 = t3 && t3.nextSibling) && 8 == t3.nodeType && !t3.data.startsWith("$s"); ) ;
  return t3;
}
function A(n2, t3, r3, i3) {
  var f4, u3 = n2.key, o4 = n2.type, e3 = t3[r3], l3 = e3 && !(2 & e3.__u);
  if (null === e3 && null == u3 || l3 && u3 == e3.key && o4 == e3.type) return r3;
  if (i3 > (l3 ? 1 : 0)) {
    for (f4 = r3 - 1; f4 >= 0; f4--) if ((e3 = t3[f4]) && !(2 & e3.__u) && u3 == e3.key && o4 == e3.type) return f4;
    for (f4 = r3 + 1; f4 < t3.length; f4++) if ((e3 = t3[f4]) && !(2 & e3.__u) && u3 == e3.key && o4 == e3.type) return f4;
  }
  return -1;
}
function O(n2, t3, r3) {
  null == r3 && (r3 = ""), "-" == t3[0] ? n2.setProperty(t3, r3) : n2[t3] = r3;
}
function P(n2, t3, r3, i3, f4) {
  var u3, o4;
  if ("style" == t3) if ("string" == typeof r3) n2.style.cssText = r3;
  else {
    if ("string" == typeof i3 && (n2.style.cssText = i3 = ""), i3) for (t3 in i3) r3 && t3 in r3 || O(n2.style, t3);
    if (r3) for (t3 in r3) i3 && r3[t3] === i3[t3] || O(n2.style, t3, r3[t3]);
  }
  else if ("o" == t3[0] && "n" == t3[1]) "function" != typeof r3 && (r3 = null), (n2.__e || (n2.__e = {}))[t3] = r3, r3 && "function" == typeof i3 || (o4 = a[t3] || (a[t3] = T(t3)), (n2.__a || (n2.__a = {}))[t3] = c, u3 = t3 != (t3 = t3.replace(l, "$1")), (t3 = t3.slice(2))[0] < "a" && (t3 = t3.toLowerCase()), r3 ? n2.addEventListener(t3, o4, u3) : n2.removeEventListener(t3, o4, u3));
  else {
    if ("http://www.w3.org/2000/svg" == f4) t3 = t3.replace(/xlink(H|:h)/, "h").replace(/sName$/, "s");
    else if ("width" != t3 && "height" != t3 && "href" != t3 && "list" != t3 && "form" != t3 && "tabIndex" != t3 && "download" != t3 && "rowSpan" != t3 && "colSpan" != t3 && "role" != t3 && "popover" != t3 && t3 in n2) try {
      return void (n2[t3] = null == r3 ? "" : r3);
    } catch (n3) {
    }
    if ("function" == typeof r3) return;
    null == r3 || false === r3 && "-" != t3[4] ? n2.removeAttribute(t3) : n2.setAttribute(t3, "popover" == t3 && 1 == r3 ? "" : r3);
  }
}
function T(t3) {
  return function(r3) {
    var i3 = this.__e;
    if (i3) {
      if (i3 = i3[t3], null == r3[e]) r3[e] = c++;
      else if (r3[e] < this.__a[t3]) return;
      return i3(n.event ? n.event(r3) : r3);
    }
  };
}
function N(t3, r3, i3, f4, u3, o4, e3, l3, c3, a4) {
  var s3, p3, v3, w2, d2, k2, b, m3, M, C3, j3, H2, I2, q, A3, O3, P3, T2, N2 = r3.type;
  if (r3.constructor !== h) return null;
  128 & i3.__u && (c3 = 32 & i3.__u, s3 = i3.__c.__z) && (r3.__u |= c3, p3 = o4 = [], 8 == s3.nodeType ? l3 = V(s3, o4) : o4.push(s3), l3 = o4[0] || l3), (s3 = n.__b) && s3(r3);
  n: if ("function" == typeof N2) {
    v3 = e3.length;
    try {
      if (m3 = r3.props, M = (s3 = N2.prototype) && s3.render, C3 = (s3 = N2.contextType) && f4[s3.__c], j3 = s3 ? C3 ? C3.props.value : s3.__ : f4, (w2 = i3.__c) ? (r3.__c = w2, 2 & w2.__g && (w2.__g |= 1)) : (M ? r3.__c = w2 = new N2(m3, j3) : (r3.__c = w2 = new x(m3, j3), w2.constructor = N2, w2.render = G), C3 && C3.sub(w2), w2.state || (w2.state = {}), w2.__n = f4, w2.__g |= 8, w2.__h = [], w2.__k = []), M && (w2.__s || (w2.__s = w2.state), N2.getDerivedStateFromProps && (w2.__s == w2.state && (w2.__s = _({}, w2.__s)), _(w2.__s, N2.getDerivedStateFromProps(m3, w2.__s)))), d2 = w2.props, k2 = w2.state, w2.__v = r3, i3.__c) {
        if (m3 !== d2 && M && !N2.getDerivedStateFromProps && w2.componentWillReceiveProps && w2.componentWillReceiveProps(m3, j3), r3.__v == i3.__v && !(8 & w2.__g) || !(4 & w2.__g) && w2.shouldComponentUpdate && false === w2.shouldComponentUpdate(m3, w2.__s, j3)) {
          r3.__v != i3.__v && (w2.props = m3, w2.state = w2.__s, w2.__g &= -9), r3.__e = i3.__e, r3.__k = i3.__k, r3.__k.some(function(n2) {
            n2 && (n2.__ = r3);
          }), y.push.apply(w2.__h, w2.__k), w2.__k = [], w2.__h.length && e3.push(w2), l3 = S(i3);
          break n;
        }
        w2.componentWillUpdate && w2.componentWillUpdate(m3, w2.__s, j3), M && w2.componentDidUpdate && w2.__h.push(function() {
          w2.componentDidUpdate(d2, k2, b);
        });
      } else M && !N2.getDerivedStateFromProps && w2.componentWillMount && w2.componentWillMount(), M && w2.componentDidMount && w2.__h.push(w2.componentDidMount);
      w2.context = j3, w2.props = m3, w2.__P = t3, w2.__g &= -5, H2 = n.__r, I2 = M ? 1 : 25;
      do {
        w2.__g &= -9, H2 && H2(r3), s3 = w2.render(w2.props, w2.state = w2.__s, w2.context);
      } while (8 & w2.__g && --I2);
      M && (y.push.apply(w2.__h, w2.__k), w2.__k = []), w2.state = w2.__s, w2.getChildContext && (f4 = _({}, f4, w2.getChildContext())), M && i3.__c && w2.getSnapshotBeforeUpdate && (b = w2.getSnapshotBeforeUpdate(d2, k2)), q = s3 && s3.type === $ && null == s3.key ? s3.props.children : s3, m3.__P && (s3 = l3, u3 = (t3 = m3.__P).namespaceURI, c3 = o4 = null, i3.props && i3.props.__P != t3 && (i3.__k.some(function(n2) {
        n2 && F(n2, n2);
      }), i3.__k = null), l3 = i3.__k && S(i3, 0)), l3 = L(t3, q, r3, i3, f4, u3, o4, e3, l3, c3, a4), m3.__P && (r3.__e = null, l3 = s3), r3.__u &= -161, p3 && p3.some(g), w2.__h.length && e3.push(w2), 1 & w2.__g && (w2.__g &= -4);
    } catch (t4) {
      if (e3.length = v3, r3.__v = null, c3 || o4) if (t4 && t4.then) {
        if (r3.__u |= 128 | c3, o4) {
          for (~(P3 = o4.indexOf(l3 || void 0)) || (P3 = o4.length); (T2 = o4[P3 - 1]) && 8 == T2.nodeType; ) P3--;
          for (; P3 < o4.length; P3++) if (T2 = o4[P3]) if (o4[P3] = null, A3) {
            if (T2 == O3) break;
          } else {
            if (8 != T2.nodeType) break;
            T2.data.startsWith("$s") && (O3 = V(A3 = T2));
          }
        }
        if (!A3) {
          for (; l3 && 8 == l3.nodeType && l3.nextSibling; ) l3 = l3.nextSibling;
          A3 = l3;
        }
        (s3 = V(A3 = r3.__c.__z || (r3.__c.__z = A3))) ? (r3.__e = A3, l3 = s3) : r3.__e = l3, l3 = l3 && l3.nextSibling;
      } else o4 && o4.some(g);
      else r3.__e = i3.__e;
      r3.__k || (r3.__k = i3.__k || []), r3.__k.some(function(n2) {
        n2 && (n2.__ = r3);
      }), t4 && t4.then || z(r3), (s3 = i3.__c) && s3.__v != r3 && ((r3.__c = s3).__v = r3), n.__e(t4, r3, i3);
    }
  } else l3 = r3.__e = D(i3.__e, r3, i3, f4, u3, o4, e3, c3, a4, t3);
  return (s3 = n.diffed) && s3(r3), l3;
}
function V(n2, t3) {
  if (n2 && 8 == n2.nodeType && n2.data.startsWith("$s")) for (var r3 = 1; n2 = n2.nextSibling; ) {
    if (8 == n2.nodeType) {
      if (n2.data.startsWith("$s")) r3++;
      else if (n2.data.startsWith("/$s") && !--r3) return n2;
    }
    t3 && t3.push(n2);
  }
}
function z(n2) {
  n2 && (n2.__c && (n2.__c.__g |= 4), n2.__k && n2.__k.some(z));
}
function B(t3, r3, i3) {
  for (var f4 = 0; f4 < i3.length; ) E(i3[f4++], i3[f4++], i3[f4++]);
  n.__c && n.__c(r3, t3), t3.some(function(r4) {
    try {
      t3 = r4.__h, r4.__h = [], t3.some(function(n2) {
        n2.call(r4);
      });
    } catch (t4) {
      n.__e(t4, r4.__v);
    }
  });
}
function D(t3, r3, i3, f4, u3, o4, e3, l3, c3, a4) {
  var s3, h3, y3, w2, _3, k2, b, m3, M = i3.props || p, $2 = r3.props, x3 = r3.type;
  if ("svg" == x3 ? u3 = "http://www.w3.org/2000/svg" : "math" == x3 ? u3 = "http://www.w3.org/1998/Math/MathML" : u3 || (u3 = "http://www.w3.org/1999/xhtml"), o4) {
    for (s3 = 0; s3 < o4.length; s3++) if ((_3 = o4[s3]) && (x3 ? _3.localName == x3 : 3 == _3.nodeType)) {
      t3 = _3, o4[s3] = null;
      break;
    }
  }
  if (!t3) {
    if (m3 = a4.ownerDocument || document, !x3) return m3.createTextNode($2);
    t3 = m3.createElementNS(u3, x3, $2.is ? $2 : a4), l3 && (n.__m && n.__m(r3, o4), l3 = false), o4 = null;
  }
  if (x3) {
    if (a4 = "template" == x3 && t3.content || t3, o4 = "textarea" == x3 && null != $2.defaultValue ? null : o4 && d.call(a4.childNodes), !l3 && o4) for (M = {}, s3 = 0; s3 < t3.attributes.length; s3++) M[(_3 = t3.attributes[s3]).name] = _3.value;
    for (s3 in M) _3 = M[s3], "dangerouslySetInnerHTML" == s3 ? y3 = _3 : "children" == s3 || s3 in $2 || "value" == s3 && "defaultValue" in $2 || "checked" == s3 && "defaultChecked" in $2 || P(t3, s3, null, _3, u3);
    for (s3 in $2) _3 = $2[s3], "children" == s3 ? w2 = _3 : "dangerouslySetInnerHTML" == s3 ? h3 = _3 : "value" == s3 ? k2 = _3 : "checked" == s3 ? b = _3 : l3 && "function" != typeof _3 || M[s3] === _3 || P(t3, s3, _3, M[s3], u3);
    h3 ? (l3 || y3 && (h3.__html == y3.__html || h3.__html == t3.innerHTML) || (t3.innerHTML = h3.__html), r3.__k = []) : (y3 && (t3.textContent = ""), ("foreignObject" == x3 || "http://www.w3.org/1998/Math/MathML" == u3 && v.test(x3)) && (u3 = "http://www.w3.org/1999/xhtml"), L(a4, w2, r3, i3, f4, u3, o4, e3, o4 ? o4[0] : i3.__k && S(i3, 0), l3, c3), o4 && o4.some(g)), l3 && "textarea" != x3 || (s3 = "value", "progress" == x3 && null == k2 ? t3.removeAttribute(s3) : null == k2 || k2 === t3[s3] && ("progress" != x3 || k2) || P(t3, s3, k2, M[s3], u3), s3 = "checked", null != b && b != t3[s3] && P(t3, s3, b, M[s3], u3));
  } else M === $2 || l3 && t3.data == $2 || (t3.data = $2);
  return t3;
}
function E(t3, r3, i3, f4) {
  try {
    "function" == typeof t3 ? r3 ? r3.__x = t3(r3) || 1 : f4 && (f4 = f4.__c || f4.__e) && (r3 = f4.__x) && (f4.__x = null, "function" == typeof r3 ? r3() : t3(null)) : t3.current = r3;
  } catch (t4) {
    n.__e(t4, i3);
  }
}
function F(t3, r3, i3) {
  var f4, u3, o4, e3;
  if (n.unmount && n.unmount(t3), !(f4 = t3.ref) || f4.current && f4.current != t3.__e || E(f4, null, r3, t3), f4 = t3.__c) {
    if (f4.componentWillUnmount) try {
      f4.componentWillUnmount();
    } catch (t4) {
      n.__e(t4, r3);
    }
    f4.__P = f4.__n = null;
  }
  if (f4 = t3.__k) for (e3 = 0; e3 < f4.length; e3++) f4[e3] && F(f4[e3], r3, "function" != typeof t3.type || i3 && !t3.props.__P);
  i3 || ((f4 = t3.__c) && (f4 = f4.__z) && (u3 = V(f4, o4 = [])) && (f4 == t3.__e && o4.some(g), g(u3), g(f4)), g(t3.__e)), t3.__e = t3.__c = t3.__ = null;
}
function G(n2, t3, r3) {
  return this.constructor(n2, r3);
}
function J(t3, r3) {
  var i3, f4, u3, o4;
  n.__ && n.__(t3, r3), 9 == r3.nodeType && (r3 = r3.documentElement), f4 = (i3 = t3 && 32 & t3.__u) ? null : r3.__k, r3.__k = m($, { children: [t3] }), u3 = [], o4 = [], N(r3, r3.__k, f4 || p, p, r3.namespaceURI, f4 ? null : r3.firstChild ? d.call(r3.childNodes) : null, u3, f4 ? f4.__e : r3.firstChild, i3, o4), B(u3, r3.__k, o4), r3.__k.props.children = null;
}
n = { __e: function(n2, t3, r3, i3) {
  for (var f4, o4, e3; t3 = t3.__; ) if ((f4 = t3.__c) && (t3 = f4.__v) && !(1 & f4.__g)) {
    f4.__g |= 4;
    try {
      if ((e3 = (o4 = f4.constructor) && o4.getDerivedStateFromError) && f4.setState(o4.getDerivedStateFromError(n2)), f4.componentDidCatch && (f4.componentDidCatch(n2, i3 || {}), e3 = 1), e3 && 8 & f4.__g) return void (f4.__g |= 2);
    } catch (t4) {
      n2 = t4;
    }
  }
  throw u = 0, n2;
} }, t = 0, r = function(n2) {
  return null != n2 && n2.constructor === h;
}, x.prototype.setState = function(n2, t3) {
  var r3 = this.__s;
  r3 && r3 != this.state || (r3 = this.__s = _({}, this.state)), "function" == typeof n2 && (n2 = n2(_({}, r3), this.props)), n2 && (_(r3, n2), this.__v && (t3 && this.__k.push(t3), C(this)));
}, x.prototype.forceUpdate = function(n2) {
  this.__v && (this.__g |= 4, n2 && this.__h.push(n2), C(this));
}, x.prototype.render = $, i = [], u = 0, o = function(n2, t3) {
  return n2.__v.__b - t3.__v.__b;
}, e = /* @__PURE__ */ Symbol(), l = /(PointerCapture)$|Capture$/i, c = 0, a = {}, s = 0;

// node_modules/preact/hooks/dist/hooks.mjs
var t2;
var r2;
var u2;
var o2 = Object.is;
var i2 = 0;
var f2 = [];
var c2 = [];
var e2 = n;
var a2 = e2.__r;
var v2 = e2.diffed;
var l2 = e2.__c;
var h2 = e2.unmount;
function m2(n2) {
  var u3 = t2++;
  e2.__h && e2.__h(r2, u3, i2 || n2), i2 = 0;
  var o4 = r2.__H || (r2.__H = { __: [], __h: [] });
  return o4.__[u3] || (o4.__[u3] = {});
}
function s2(n2) {
  return i2 = 1, p2(D2, n2);
}
function p2(n2, t3, u3) {
  var i3, f4 = m2(2);
  return f4.t = n2, f4.__c || (f4.__ = [u3 ? u3(t3) : D2(void 0, t3), function(n3) {
    var t4 = (f4.__N || f4.__)[0], r3 = f4.t(t4, n3);
    o2(t4, r3) || (f4.__N = [r3, f4.__[1]], f4.__c.setState({}));
  }], f4.__c = r2, r2.__f || (r2.__f = true, r2.shouldComponentUpdate = (i3 = r2.shouldComponentUpdate, function(n3, t4, r3) {
    var u4 = this.__H;
    if (!u4) return true;
    var f5 = false, c3 = this.props != n3;
    if (u4.__.some(function(n4) {
      n4.__N && (f5 = true, o2(n4.__[0], n4.__N[0]) || (c3 = true));
    }), i3) {
      var e3 = i3.call(this, n3, t4, r3);
      return f5 ? e3 || c3 : e3;
    }
    return !f5 || c3;
  }))), f4.__;
}
function y2(n2, t3) {
  var u3 = m2(3);
  !e2.__s && C2(u3.__H, t3) && (u3.__P = true, u3.__ = n2, u3.u = t3, r2.__H.__h.push(u3));
}
function _2(n2) {
  return i2 = 5, A2(function() {
    return { current: n2 };
  }, []);
}
function A2(n2, t3) {
  var r3 = m2(7);
  return C2(r3.__H, t3) && (r3.__ = n2(), r3.__H = t3), r3.__;
}
function j2() {
  for (var n2 = m2(11), t3 = r2.__v; !n2.__; ) {
    var u3 = t3.__c || t3, o4 = u3.__m || !t3.__ && (u3.__m = ["P0", 0]);
    o4 && (n2.__ = o4[0] + "-" + o4[1]++), t3 = t3.__;
  }
  return n2.__;
}
function x2(n2) {
  for (var t3, r3 = [], u3 = function() {
    try {
      z2(t3);
    } catch (u4) {
      n2 ? e2.__e(u4, { __: (t3 = t3.__P) && t3.__v }) : (t3.__c = function() {
        throw u4;
      }, r3.push(t3));
    }
  }; t3 = c2.shift(); ) u3();
  c2 = r3;
}
function O2() {
  var n2;
  do {
    for (x2(1); n2 = f2.shift(); ) {
      var t3 = n2.__H;
      if (n2.__P && t3) try {
        t3.__h.some(z2), t3.__h.some(B2), t3.__h = [];
      } catch (r3) {
        t3.__h = [], e2.__e(r3, n2.__v);
      }
    }
  } while (c2.length);
}
e2.__k = x2, e2.__r = function(n2) {
  a2 && a2(n2);
  var u3 = n2.__c, o4 = u3.__H;
  o4 && (r2 == u3 ? u3.__h = [] : (o4.__h.some(z2), o4.__h.some(B2)), o4.__h = [], o4.__.some(function(n3) {
    n3.__N && (n3.__ = n3.__N), n3.u = n3.__N = void 0;
  })), r2 = u3, t2 = 0;
}, e2.diffed = function(n2) {
  v2 && v2(n2);
  var t3 = n2.__c;
  t3 && t3.__H && (t3.__H.__h.length && k(f2.push(t3)), t3.__H.__.some(function(n3) {
    n3.u && (n3.__H = n3.u);
  })), r2 = null;
}, e2.__c = function(n2, t3) {
  t3.some(function(n3) {
    try {
      n3.__h.some(z2), n3.__h = n3.__h.filter(function(n4) {
        return !n4.__ || B2(n4);
      });
    } catch (t4) {
      n3.__h = [function() {
        throw t4;
      }];
    }
  }), l2 && l2(n2, t3);
}, e2.unmount = function(n2) {
  h2 && h2(n2);
  var t3, r3, u3 = n2.__c;
  u3 && u3.__H && (u3.__H.__.some(function(u4) {
    try {
      if (u4.__P && u4.__c) {
        if (void 0 === r3) {
          for (r3 = n2.__; r3 && (!r3.__c || !r3.__c.__P); ) r3 = r3.__;
          r3 = r3 && r3.__c;
        }
        u4.__P = r3, k(c2.push(u4));
      } else z2(u4);
    } catch (n3) {
      t3 = n3;
    }
  }), u3.__H = void 0, t3 && e2.__e(t3, u3.__v));
};
var P2 = "function" == typeof requestAnimationFrame;
function g2(n2) {
  var t3 = function() {
    clearTimeout(r3), P2 && cancelAnimationFrame(u3), setTimeout(n2);
  }, r3 = setTimeout(t3, 35), u3 = P2 && requestAnimationFrame(t3);
}
function k(n2) {
  1 != n2 && u2 == e2.requestAnimationFrame || ((u2 = e2.requestAnimationFrame) || g2)(O2);
}
function z2(n2) {
  var t3 = n2.__c;
  "function" == typeof t3 && (n2.__c = void 0, t3());
}
function B2(n2) {
  n2.__c = n2.__();
}
function C2(n2, t3) {
  return !n2 || n2.length != t3.length || t3.some(function(t4, r3) {
    return !o2(t4, n2[r3]);
  });
}
function D2(n2, t3) {
  return "function" == typeof t3 ? t3(n2) : t3;
}

// src/api.ts
var SECRET = "secret";
var NotPaired = class extends Error {
};
function isPaired() {
  return localStorage.getItem(SECRET) !== null;
}
async function pair(code3) {
  const body = { code: code3 };
  const response = await fetch("/api/pair", { method: "POST", body: JSON.stringify(body) });
  if (response.status === 401) return false;
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  const paired = await response.json();
  localStorage.setItem(SECRET, paired.secret);
  return true;
}
var PATIENCE = 1e4;
async function send(message) {
  const signal = AbortSignal.timeout(PATIENCE);
  const response = await request("/api/send", { body: JSON.stringify(message), signal });
  return response.json();
}
async function request(path, init) {
  const secret = localStorage.getItem(SECRET);
  if (secret === null) throw new NotPaired();
  const headers = { Authorization: `Bearer ${secret}` };
  const response = await fetch(path, { ...init, method: "POST", headers });
  if (response.status === 401) {
    if (localStorage.getItem(SECRET) === secret) localStorage.removeItem(SECRET);
    throw new NotPaired();
  }
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  return response;
}

// src/pairing.module.css
var label = "pairing_label";
var code = "pairing_code";

// src/states.module.css
var good = "states_good";
var warning = "states_warning";
var bad = "states_bad";
var quiet = "states_quiet";
var working = "states_working";
var needsYou = "states_needsYou";
var waiting = "states_waiting";
var onHold = "states_onHold";
var over = "states_over";
var old = "states_old";

// src/status.ts
var COLORS = {
  good,
  warning,
  bad,
  quiet
};
var SYMBOLS = {
  "●": working,
  "✓": good,
  "✗": bad,
  "!": needsYou,
  "?": needsYou,
  "◆": needsYou,
  "○": waiting,
  "■": onHold
};
function colorOf(symbol) {
  return SYMBOLS[symbol] ?? over;
}
var STATES = {
  active: ["good", "active"],
  draining: ["warning", "finishing current work"],
  idle: ["quiet", "idle"],
  paused: ["warning", "paused"],
  stopped: ["quiet", "stopped"]
};
function nameOf(project) {
  return project.path.split("/").pop() || project.path;
}
function status(connection, { last }) {
  if (connection === "lost") return ["bad", "Not connected. Trying again..."];
  if (connection !== "connected" || !last || isOpening(last)) return ["quiet", "Connecting..."];
  return problemIn(last) ?? ["good", "Connected"];
}
function isOpening(message) {
  return message.type === "project" && !message.overview && message.project.state !== "stopped";
}
function problemIn(message) {
  switch (message.type) {
    case "failed":
      return ["bad", message.message];
    case "no_daemon":
      return message.reason === "incompatible" ? ["bad", "The daemon has another version. End `choreographer web` and start it again."] : ["warning", "The daemon is not running. It starts when you open Choreographer on your computer."];
    default:
      return void 0;
  }
}

// node_modules/preact/jsx-runtime/dist/jsxRuntime.mjs
var f3 = /* @__PURE__ */ Symbol.for("pv");
var o3 = 0;
function a3(t3, e3, n2, u3, a4, i3) {
  e3 || (e3 = {});
  var c3, l3, p3 = e3;
  if ("ref" in p3 && "function" != typeof t3) for (l3 in p3 = {}, e3) "ref" == l3 ? c3 = e3[l3] : p3[l3] = e3[l3];
  var s3 = { type: t3, props: p3, key: n2, ref: c3, __k: null, __: null, __b: 0, __e: null, __c: null, constructor: f3, __v: --o3, __i: -1, __u: 0 };
  return (a4 || i3) && (s3.__source = a4, s3.__self = i3), n.vnode && n.vnode(s3), s3;
}

// src/pairing.tsx
function Pairing({ onPaired }) {
  const [code3, setCode] = s2("");
  const [problem, setProblem] = s2("");
  const submit = async (event) => {
    event.preventDefault();
    setProblem("");
    try {
      if (await pair(code3)) return onPaired();
      setProblem("This code is wrong or not valid any more. Press enter in the terminal for a new one.");
    } catch {
      setProblem("The server cannot be reached.");
    }
  };
  return /* @__PURE__ */ a3("main", { children: [
    /* @__PURE__ */ a3("h1", { children: "Choreographer" }),
    /* @__PURE__ */ a3("form", { onSubmit: submit, children: [
      /* @__PURE__ */ a3("label", { class: label, for: "code", children: [
        "Enter the code that ",
        /* @__PURE__ */ a3("code", { children: "choreographer web" }),
        " shows in the terminal."
      ] }),
      /* @__PURE__ */ a3(
        "input",
        {
          class: code,
          id: "code",
          value: code3,
          onInput: (event) => setCode(event.currentTarget.value),
          autocomplete: "off",
          autocapitalize: "characters",
          spellcheck: false,
          required: true
        }
      ),
      /* @__PURE__ */ a3("button", { type: "submit", children: "Connect this device" }),
      /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: problem })
    ] })
  ] });
}

// src/links.module.css
var link = "links_link";
var back = "links_back";

// src/route.ts
var CHANGED = "route-changed";
function current() {
  const parts = new URLSearchParams(location.hash.slice(1));
  const number2 = (name2) => {
    const text2 = parts.get(name2) ?? "";
    return /^\d{1,15}$/.test(text2) ? Number(text2) : void 0;
  };
  const project = number2("project");
  const id = number2("question");
  if (project === void 0 || id === void 0) return { project };
  const work = number2("work");
  if (parts.has("work") && work === void 0) return { project };
  return { project, question: { work: work ?? null, id } };
}
function useRoute() {
  const [route, setRoute] = s2(current);
  y2(() => {
    const update = () => setRoute(current());
    addEventListener("popstate", update);
    addEventListener(CHANGED, update);
    return () => {
      removeEventListener("popstate", update);
      removeEventListener(CHANGED, update);
    };
  }, []);
  return route;
}
function addressOf({ project, question }) {
  if (project === void 0) return location.pathname;
  const address = `#project=${project}`;
  if (!question) return address;
  const work = question.work === null ? "" : `&work=${question.work}`;
  return `${address}${work}&question=${question.id}`;
}
function goTo(route) {
  history.pushState({ isFromAbove: true }, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
  scrollTo(0, 0);
}
function goUpTo(route) {
  if (history.state?.isFromAbove) return history.back();
  history.replaceState(null, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}

// src/links.tsx
function PageLink({ to, class: name2, children }) {
  const open2 = (event) => {
    event.preventDefault();
    goTo(to);
  };
  return /* @__PURE__ */ a3("a", { class: `${link} ${name2 ?? ""}`, href: addressOf(to), onClick: open2, children });
}
function BackLink({ to, children }) {
  const open2 = (event) => {
    event.preventDefault();
    goUpTo(to);
  };
  return /* @__PURE__ */ a3("a", { class: back, href: addressOf(to), onClick: open2, children: [
    "‹ ",
    children
  ] });
}

// src/live.ts
var SILENCE = 25e3;
var LONGEST_WAIT = 5e3;
function add(heard, message) {
  switch (message.type) {
    case "questions":
      return { ...heard, questions: message.questions };
    case "tasks":
      return { ...heard, sections: message.sections };
    case "projects":
      return { ...heard, last: message, projects: message.projects };
    case "project": {
      const overview = message.overview ?? heard.overview;
      return { ...heard, last: message, project: message.project, overview };
    }
    default:
      return { ...heard, last: message };
  }
}
function useLive(project, onNotPaired) {
  const [connection, setConnection] = s2("connecting");
  const [heard, hear] = p2(add, {});
  y2(
    () => connect(project, hear, (connection2) => {
      setConnection(connection2);
      if (connection2 === "not_paired") onNotPaired();
    }),
    [project]
  );
  return [connection, heard];
}
function connect(project, onMessage, onConnection) {
  let current2 = new AbortController();
  let isOver = false;
  let heard = 0;
  let wait = 1e3;
  let wake = () => {
  };
  const run2 = async () => {
    onConnection("connecting");
    while (!isOver) {
      current2 = new AbortController();
      heard = Date.now();
      try {
        if (await open2()) {
          const body = { project };
          const response = await request("/api/live", {
            signal: current2.signal,
            body: JSON.stringify(body)
          });
          if (isOver) return;
          onConnection("connected");
          wait = 1e3;
          await read(response, (message) => !isOver && onMessage(message), () => heard = Date.now());
          if (!isOver) onConnection("lost");
        }
      } catch (error) {
        if (isOver) return;
        if (error instanceof NotPaired) return end("not_paired");
        onConnection("lost");
      }
      if (isOver) return;
      await new Promise((resolve) => {
        wake = resolve;
        setTimeout(resolve, wait);
      });
      wait = Math.min(wait * 2, LONGEST_WAIT);
    }
  };
  const open2 = async () => {
    if (project === null) return true;
    const answer = await send({ type: "open_project", project });
    if (isOver) return false;
    onConnection("connected");
    onMessage(answer);
    return answer.type === "project";
  };
  const again = () => {
    wait = 1e3;
    current2.abort();
    wake();
  };
  const watch = () => {
    if (Date.now() - heard > SILENCE) current2.abort();
  };
  const onVisible = async () => {
    if (document.visibilityState !== "visible") return;
    if (Date.now() - heard > SILENCE / 2) return again();
    try {
      const message = await send({ type: "list_projects" });
      if (!isOver && project === null) onMessage(message);
    } catch {
      again();
    }
  };
  const timer = setInterval(watch, 5e3);
  document.addEventListener("visibilitychange", onVisible);
  window.addEventListener("online", again);
  const stop = () => {
    isOver = true;
    clearInterval(timer);
    document.removeEventListener("visibilitychange", onVisible);
    window.removeEventListener("online", again);
    current2.abort();
    wake();
  };
  const end = (connection) => {
    stop();
    onConnection(connection);
  };
  void run2();
  return stop;
}
async function read(response, onMessage, onHeard) {
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  let rest = "";
  for (; ; ) {
    const { done, value } = await reader.read();
    if (done) return;
    onHeard();
    const parts = (rest + value).split("\n\n");
    rest = parts.pop() ?? "";
    for (const part2 of parts) {
      if (part2.startsWith("data: ")) onMessage(JSON.parse(part2.slice("data: ".length)));
    }
  }
}

// src/needs.module.css
var needs = "needs_needs";
var list = "needs_list";
var need = "needs_need";
var open = "needs_open";
var kind = "needs_kind";
var title = "needs_title";

// src/needs.tsx
function Needs({ project, needs: needs2 }) {
  const hasOther = needs2.some((need2) => need2.about && !pageOf(project, need2));
  return /* @__PURE__ */ a3("section", { class: needs, children: [
    /* @__PURE__ */ a3("h2", { children: [
      "NEEDS YOU",
      needs2.length > 0 && ` ${needs2.length}`
    ] }),
    needs2.length === 0 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: "Nothing right now." }),
    /* @__PURE__ */ a3("ul", { class: list, children: needs2.map((need2) => /* @__PURE__ */ a3(NeedItem, { need: need2, to: pageOf(project, need2) }, keyOf(need2))) }),
    hasOther && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: "For now, you decide about those without › in the TUI on your computer." })
  ] });
}
function NeedItem({ need: need2, to }) {
  const content2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `${kind} ${colorOf(need2.symbol)}`, children: [
      need2.symbol,
      " ",
      need2.words
    ] }),
    /* @__PURE__ */ a3("p", { class: title, children: need2.title })
  ] });
  if (!to) return /* @__PURE__ */ a3("li", { class: need, children: content2 });
  return /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(PageLink, { class: open, to, children: content2 }) });
}
function pageOf(project, { about }) {
  if (about?.type !== "question") return void 0;
  return { project, question: { work: about.work, id: about.id } };
}
function keyOf({ words, about }) {
  if (!about) return words;
  const work = about.type === "question" ? about.work : "";
  return `${words} ${about.type} ${work} ${about.id}`;
}

// src/now.module.css
var now = "now_now";
var list2 = "now_list";
var agent = "now_agent";
var name = "now_name";
var does = "now_does";

// src/now.tsx
function Now({ agents }) {
  return /* @__PURE__ */ a3("section", { class: now, children: [
    /* @__PURE__ */ a3("h2", { children: "NOW" }),
    agents.length === 0 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: "Nothing runs." }),
    /* @__PURE__ */ a3("ul", { class: list2, children: agents.map((agent2) => /* @__PURE__ */ a3("li", { class: agent, children: [
      /* @__PURE__ */ a3("span", { class: colorOf(agent2.symbol), children: agent2.symbol }),
      /* @__PURE__ */ a3("div", { children: [
        /* @__PURE__ */ a3("p", { class: name, children: agent2.name }),
        /* @__PURE__ */ a3("p", { class: does, children: agent2.does })
      ] })
    ] }, agent2.work ?? "planner")) })
  ] });
}

// src/project.module.css
var state = "project_state";

// src/dismiss.module.css
var first = "dismiss_first";
var confirm = "dismiss_confirm";
var yes = "dismiss_yes";

// src/dismiss.tsx
function Dismiss({ isDisabled, onDismiss }) {
  const [isAsking, setAsking] = s2(false);
  if (!isAsking) {
    return /* @__PURE__ */ a3("button", { class: first, type: "button", disabled: isDisabled, onClick: () => setAsking(true), children: "Dismiss" });
  }
  return /* @__PURE__ */ a3("section", { class: confirm, children: [
    /* @__PURE__ */ a3("button", { type: "button", onClick: () => setAsking(false), children: "No, keep it" }, "no"),
    /* @__PURE__ */ a3("p", { role: "alert", children: "Dismiss this question without an answer? The planner is told." }),
    /* @__PURE__ */ a3("button", { class: yes, type: "button", disabled: isDisabled, onClick: onDismiss, children: "Yes, dismiss it" }, "yes")
  ] });
}

// src/drafts.ts
var EMPTY = { options: [], hasOwn: false, own: "", comment: "" };
var keyOf2 = (project, question) => `draft ${addressOf({ project, question })}`;
function readDraft(project, place) {
  const text2 = sessionStorage.getItem(keyOf2(project, place));
  return text2 === null ? void 0 : JSON.parse(text2);
}
function keepDraft(project, place, draft) {
  try {
    sessionStorage.setItem(keyOf2(project, place), JSON.stringify(draft));
  } catch {
  }
}
function removeDraft(project, place) {
  sessionStorage.removeItem(keyOf2(project, place));
}
function answerOf(draft, part2, number2) {
  const own = draft.hasOwn || part2.options.length === 0 ? draft.own.trim() : "";
  if (draft.options.length === 0 && !own) return void 0;
  if (draft.hasOwn && !own) return void 0;
  const comment2 = draft.options.length > 0 ? draft.comment.trim() : "";
  return { question: number2, options: draft.options, own, comment: comment2 };
}

// src/markdown.module.css
var markdown = "markdown_markdown";
var text = "markdown_text";
var heading = "markdown_heading";
var list3 = "markdown_list";
var quote = "markdown_quote";
var wide = "markdown_wide";
var code2 = "markdown_code";
var table = "markdown_table";
var rule = "markdown_rule";
var link2 = "markdown_link";

// src/markdown.tsx
function Markdown({ blocks }) {
  return /* @__PURE__ */ a3("div", { class: markdown, children: blocks.map(drawBlock) });
}
function drawBlock(block, key) {
  switch (block.type) {
    case "paragraph":
      return /* @__PURE__ */ a3("p", { class: text, children: block.content.map(drawInline) }, key);
    case "heading": {
      const Heading = block.level <= 2 ? "h3" : "h4";
      return /* @__PURE__ */ a3(Heading, { class: heading, children: block.content.map(drawInline) }, key);
    }
    case "code":
      return /* @__PURE__ */ a3("pre", { class: wide, tabIndex: 0, children: /* @__PURE__ */ a3("code", { children: block.text }) }, key);
    case "quote":
      return /* @__PURE__ */ a3("blockquote", { class: quote, children: block.blocks.map(drawBlock) }, key);
    case "list": {
      const List = block.items.some((item3) => item3.number !== null) ? "ol" : "ul";
      return /* @__PURE__ */ a3(List, { class: list3, children: block.items.map((item3, index) => /* @__PURE__ */ a3("li", { value: item3.number ?? void 0, children: item3.blocks.map(drawBlock) }, index)) }, key);
    }
    case "table":
      return /* @__PURE__ */ a3("div", { class: wide, tabIndex: 0, children: /* @__PURE__ */ a3("table", { class: table, children: [
        /* @__PURE__ */ a3("thead", { children: /* @__PURE__ */ a3("tr", { children: block.head.map((cell, index) => /* @__PURE__ */ a3("th", { children: cell.map(drawInline) }, index)) }) }),
        /* @__PURE__ */ a3("tbody", { children: block.rows.map((row2, index) => /* @__PURE__ */ a3("tr", { children: row2.map((cell, index2) => /* @__PURE__ */ a3("td", { children: cell.map(drawInline) }, index2)) }, index)) })
      ] }) }, key);
    case "rule":
      return /* @__PURE__ */ a3("hr", { class: rule }, key);
  }
}
function drawInline(inline, key) {
  switch (inline.type) {
    case "text":
      return inline.text;
    case "code":
      return /* @__PURE__ */ a3("code", { class: code2, children: inline.text }, key);
    case "emphasis":
      return /* @__PURE__ */ a3("em", { children: inline.content.map(drawInline) }, key);
    case "strong":
      return /* @__PURE__ */ a3("strong", { children: inline.content.map(drawInline) }, key);
    case "strikethrough":
      return /* @__PURE__ */ a3("s", { children: inline.content.map(drawInline) }, key);
    case "link":
      return /* @__PURE__ */ a3("a", { class: link2, href: inline.address, target: "_blank", rel: "noreferrer", children: inline.content.map(drawInline) }, key);
  }
}

// src/question-part.module.css
var part = "question_part_part";
var only = "question_part_only";
var option = "question_part_option";
var row = "question_part_row";
var mark = "question_part_mark";
var content = "question_part_content";
var title2 = "question_part_title";
var comment = "question_part_comment";

// src/recommendation.module.css
var recommendation = "recommendation_recommendation";
var who = "recommendation_who";

// src/recommendation.tsx
function Recommendation({ who: who2, reason }) {
  const hasReason = reason.length > 0;
  return /* @__PURE__ */ a3("div", { class: recommendation, children: [
    /* @__PURE__ */ a3("p", { class: who, children: [
      "★ ",
      who2,
      hasReason ? ":" : " this"
    ] }),
    hasReason && /* @__PURE__ */ a3(Markdown, { blocks: reason })
  ] });
}

// src/question-part.tsx
function Part({ part: part2, title: title4, draft, isFixed, onChange }) {
  const id = j2();
  const { options, multiple } = part2;
  const choose = (number2) => {
    if (!multiple) return onChange({ ...draft, options: [number2], hasOwn: false });
    const others = draft.options.filter((one) => one !== number2);
    const isNew = others.length === draft.options.length;
    const chosen = isNew ? [...others, number2].sort((a4, b) => a4 - b) : others;
    onChange({ ...draft, options: chosen });
  };
  const useOwn = (hasOwn, own) => onChange({ ...draft, own, hasOwn, options: hasOwn && !multiple ? [] : draft.options });
  const write = (own) => useOwn(own.trim() !== "", own);
  const ownText = /* @__PURE__ */ a3(
    "textarea",
    {
      "aria-label": "My own answer",
      rows: options.length === 0 ? 4 : 2,
      placeholder: "Write my own answer",
      value: draft.own,
      readOnly: isFixed,
      onInput: (event) => write(event.currentTarget.value)
    }
  );
  return /* @__PURE__ */ a3("section", { class: part, children: [
    title4 && /* @__PURE__ */ a3("h2", { children: title4 }),
    /* @__PURE__ */ a3("div", { id: `${id}-text`, children: /* @__PURE__ */ a3(Markdown, { blocks: part2.text }) }),
    part2.note && /* @__PURE__ */ a3(Recommendation, { ...part2.note }),
    options.length === 0 ? /* @__PURE__ */ a3("div", { class: only, children: ownText }) : /* @__PURE__ */ a3("div", { role: multiple ? "group" : "radiogroup", "aria-labelledby": `${id}-text`, children: [
      multiple && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: "You can choose several." }),
      options.map((option2, index) => /* @__PURE__ */ a3(
        Option,
        {
          option: option2,
          group: id,
          multiple,
          isChosen: draft.options.includes(index + 1),
          isFixed,
          onChoose: () => choose(index + 1)
        },
        index
      )),
      /* @__PURE__ */ a3("div", { class: option, children: [
        /* @__PURE__ */ a3("label", { class: row, children: [
          /* @__PURE__ */ a3(
            "input",
            {
              class: mark,
              type: multiple ? "checkbox" : "radio",
              name: id,
              checked: draft.hasOwn,
              disabled: isFixed,
              onChange: (event) => useOwn(event.currentTarget.checked, draft.own)
            }
          ),
          /* @__PURE__ */ a3("span", { class: title2, children: "My own answer" })
        ] }),
        ownText
      ] })
    ] }),
    draft.options.length > 0 && /* @__PURE__ */ a3("label", { class: comment, children: [
      "Comment (optional)",
      /* @__PURE__ */ a3(
        "textarea",
        {
          rows: 2,
          value: draft.comment,
          readOnly: isFixed,
          onInput: (event) => onChange({ ...draft, comment: event.currentTarget.value })
        }
      )
    ] })
  ] });
}
function Option({ option: option2, group, multiple, isChosen, isFixed, onChoose }) {
  const id = j2();
  return /* @__PURE__ */ a3("label", { class: `${option} ${row}`, children: [
    /* @__PURE__ */ a3(
      "input",
      {
        class: mark,
        type: multiple ? "checkbox" : "radio",
        name: group,
        "aria-labelledby": `${id}-title`,
        "aria-describedby": `${id}-more`,
        checked: isChosen,
        disabled: isFixed,
        onChange: onChoose
      }
    ),
    /* @__PURE__ */ a3("div", { class: content, children: [
      /* @__PURE__ */ a3("div", { id: `${id}-title`, class: title2, children: /* @__PURE__ */ a3(Markdown, { blocks: option2.title }) }),
      /* @__PURE__ */ a3("div", { id: `${id}-more`, children: [
        /* @__PURE__ */ a3(Markdown, { blocks: option2.explanation }),
        option2.recommendations.map((one) => /* @__PURE__ */ a3(Recommendation, { ...one }, one.who))
      ] })
    ] })
  ] });
}

// src/question.module.css
var kind2 = "question_kind";
var notice = "question_notice";

// src/sending.ts
var SHORTEST = 600;
var sleep = (time) => new Promise((resolve) => setTimeout(resolve, time));
async function carryOut(request2, noAnswer) {
  try {
    const [answer] = await Promise.all([send(request2), sleep(SHORTEST)]);
    return problemIn(answer)?.[1];
  } catch {
    return noAnswer;
  }
}

// src/question.tsx
var NO_ANSWER = "The server did not answer. What you wrote is still here. Try again.";
function QuestionPage({ project, place, questions, isCurrent }) {
  const [kept] = s2(() => readDraft(project.id, place));
  const [drafts, setDrafts] = s2(kept?.parts);
  const [isSending, setSending] = s2(false);
  const [problem, setProblem] = s2("");
  const isShown = _2(true);
  y2(() => () => void (isShown.current = false), []);
  const open2 = questions?.find((one) => one.id === place.id && one.work === place.work);
  const last = _2(kept?.question);
  if (open2) last.current = open2;
  const question = last.current;
  const isStopped = project.state === "stopped";
  const isOver = isCurrent && !isStopped && !open2 && !isSending;
  const canSend = isCurrent && !isStopped && !!open2 && !isSending;
  const notice2 = isStopped ? "The project is stopped. Start it to answer its questions." : isOver ? "This question does not wait for an answer any more." : "";
  if (!question) {
    return /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("h1", { children: "Question" }),
      /* @__PURE__ */ a3("p", { role: "status", children: notice2 })
    ] });
  }
  const parts = drafts ?? question.parts.map(() => EMPTY);
  const change = (index, draft) => {
    const changed = parts.map((one, at) => at === index ? draft : one);
    setDrafts(changed);
    keepDraft(project.id, place, { question, parts: changed });
  };
  const send2 = async (request2) => {
    if (!canSend) return;
    setProblem("");
    setSending(true);
    const failed = await carryOut(request2, NO_ANSWER);
    if (failed === void 0) {
      removeDraft(project.id, place);
      if (isShown.current) goUpTo({ project: project.id });
      return;
    }
    setProblem(failed);
    setSending(false);
  };
  const answers = question.parts.map((part2, index) => answerOf(parts[index] ?? EMPTY, part2, index + 1));
  const given = answers.filter((answer) => answer !== void 0);
  const missing = missingIn(question, answers.map((answer) => answer !== void 0));
  const why = isCurrent ? notice2 || missing : "You can send it when the page is connected.";
  const hint = /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: why });
  const isSeveral = question.parts.length > 1;
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `${kind2} ${colorOf("?")}`, children: "? Question" }),
    /* @__PURE__ */ a3("h1", { children: question.from }),
    notice2 && /* @__PURE__ */ a3("p", { class: notice, role: "status", children: notice2 }),
    question.parts.map((part2, index) => /* @__PURE__ */ a3(
      Part,
      {
        part: part2,
        title: isSeveral ? `Question ${index + 1} of ${question.parts.length}` : "",
        draft: parts[index] ?? EMPTY,
        isFixed: isOver || isSending,
        onChange: (draft) => change(index, draft)
      },
      index
    )),
    /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: problem }),
    isOver ? hint : /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3(
        "button",
        {
          type: "button",
          disabled: !canSend || missing !== "",
          onClick: () => send2({
            type: "answer_question",
            project: project.id,
            work: place.work,
            question: place.id,
            answers: given
          }),
          children: isSending ? "Sending..." : isSeveral ? "Send answers" : "Send answer"
        }
      ),
      hint,
      place.work === null && /* @__PURE__ */ a3(
        Dismiss,
        {
          isDisabled: !canSend,
          onDismiss: () => send2({ type: "dismiss_question", project: project.id, question: place.id })
        }
      )
    ] })
  ] });
}
function missingIn({ parts }, isAnswered) {
  const open2 = isAnswered.flatMap((is, index) => is ? [] : [index + 1]);
  if (open2.length === 0) return "";
  if (parts.length === 1) {
    return parts[0]?.options.length ? "Choose an answer, or write your own." : "Write an answer.";
  }
  if (open2.length === 1) return `Question ${open2[0]} has no answer yet.`;
  return `The questions ${open2.slice(0, -1).join(", ")} and ${open2.at(-1)} have no answer yet.`;
}

// src/run-button.module.css
var run = "run_button_run";
var button = "run_button_button";

// src/run-button.tsx
var PAUSE = {
  request: "pause_project",
  name: "Pause",
  running: "Pausing...",
  meaning: "After a pause, current work finishes and nothing new starts."
};
var RESUME = {
  request: "resume_project",
  name: "Resume",
  running: "Resuming...",
  meaning: "Current work finishes and nothing new starts, until you resume."
};
var START = {
  request: "resume_project",
  name: "Start",
  running: "Starting...",
  meaning: "The project stays stopped until you start it."
};
var ACTIONS = {
  active: PAUSE,
  draining: PAUSE,
  idle: PAUSE,
  paused: RESUME,
  stopped: START
};
var NO_ANSWER2 = "The server did not answer. Look at the state, and try again.";
var LONGEST = 3e3;
var sleep2 = (time) => new Promise((resolve) => setTimeout(resolve, time));
function RunButton({ project, isCurrent }) {
  const [pressed, setPressed] = s2();
  const [problem, setProblem] = s2("");
  const isWaiting = pressed && !(pressed.isDone && pressed.from !== project.state);
  const action = isWaiting ? pressed.action : ACTIONS[project.state];
  const press = async () => {
    if (isWaiting) return;
    const from = project.state;
    setProblem("");
    setPressed({ action, from, isDone: false });
    const request2 = { type: action.request, project: project.id };
    const failed = await carryOut(request2, NO_ANSWER2);
    if (failed !== void 0) {
      setProblem(failed);
      return setPressed(void 0);
    }
    const done = { action, from, isDone: true };
    setPressed(done);
    await sleep2(LONGEST);
    setPressed((now2) => now2 === done ? void 0 : now2);
  };
  return /* @__PURE__ */ a3("section", { class: run, children: [
    /* @__PURE__ */ a3(
      "button",
      {
        class: button,
        type: "button",
        onClick: press,
        disabled: !isCurrent || !!isWaiting,
        children: isWaiting ? action.running : action.name
      }
    ),
    /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: action.meaning }),
    /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: problem })
  ] });
}

// src/tasks.module.css
var section = "tasks_section";
var list4 = "tasks_list";
var item = "tasks_item";
var title3 = "tasks_title";
var state2 = "tasks_state";
var number = "tasks_number";
var finished = "tasks_finished";

// src/tasks.tsx
function Tasks({ sections }) {
  if (sections.length === 0) return /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: "There are no tasks yet." });
  return /* @__PURE__ */ a3($, { children: sections.map(({ key, title: title4, open: open2, finished: finished2 }) => /* @__PURE__ */ a3("section", { class: section, children: [
    /* @__PURE__ */ a3("h2", { children: title4 }),
    /* @__PURE__ */ a3(Items, { items: open2 }),
    finished2.length > 0 && // The browser keeps it open, because nothing here sets `open`.
    /* @__PURE__ */ a3("details", { children: [
      /* @__PURE__ */ a3("summary", { class: finished, children: [
        finished2.length,
        " finished"
      ] }),
      /* @__PURE__ */ a3(Items, { items: finished2 })
    ] })
  ] }, key)) });
}
function Items({ items }) {
  return /* @__PURE__ */ a3("ul", { class: list4, children: items.map((item3) => /* @__PURE__ */ a3("li", { class: item, children: [
    /* @__PURE__ */ a3("p", { class: title3, children: [
      item3.task !== null && /* @__PURE__ */ a3("span", { class: number, children: [
        item3.task,
        " "
      ] }),
      item3.title
    ] }),
    /* @__PURE__ */ a3("p", { class: `${state2} ${colorOf(item3.symbol)}`, children: [
      item3.symbol,
      " ",
      item3.words
    ] })
  ] }, item3.task ?? `work ${item3.work}`)) });
}

// src/project.tsx
function ProjectPage({ id, route, onNotPaired }) {
  const [connection, heard] = useLive(id, onNotPaired);
  const { project } = heard;
  const [kind3, text2] = status(connection, heard);
  const isCurrent = kind3 === "good";
  const name2 = project ? nameOf(project) : "Project";
  const { question } = route;
  return /* @__PURE__ */ a3("main", { children: [
    question ? /* @__PURE__ */ a3(BackLink, { to: { project: id }, children: name2 }) : /* @__PURE__ */ a3(BackLink, { to: {}, children: "Projects" }),
    !question && /* @__PURE__ */ a3("h1", { children: name2 }),
    /* @__PURE__ */ a3("p", { class: COLORS[kind3], role: "status", children: text2 }),
    project && question && /* @__PURE__ */ a3(
      QuestionPage,
      {
        project,
        place: question,
        questions: heard.questions,
        isCurrent
      },
      addressOf(route)
    ),
    project && !question && /* @__PURE__ */ a3(Overview, { project, heard, isCurrent })
  ] });
}
function Overview({ project, heard, isCurrent }) {
  const { overview, sections } = heard;
  const isOpen = project.state !== "stopped";
  return /* @__PURE__ */ a3("div", { class: isCurrent ? "" : old, children: [
    isOpen && overview && /* @__PURE__ */ a3(Needs, { project: project.id, needs: overview.needs }),
    /* @__PURE__ */ a3(State, { project }),
    /* @__PURE__ */ a3(RunButton, { project, isCurrent }),
    isOpen && overview && /* @__PURE__ */ a3(Now, { agents: overview.agents }),
    isOpen && sections && /* @__PURE__ */ a3(Tasks, { sections })
  ] });
}
function State({ project }) {
  const [kind3, state3] = STATES[project.state];
  return /* @__PURE__ */ a3("section", { class: state, children: [
    /* @__PURE__ */ a3("p", { class: COLORS[kind3], children: [
      state3,
      ", ",
      project.runs,
      " of ",
      project.max_workers,
      " workers"
    ] }),
    project.state === "stopped" && project.problem && // Otherwise it is in NEEDS YOU.
    /* @__PURE__ */ a3("p", { class: COLORS.bad, children: project.problem }),
    project.state === "active" && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: "Work goes on while your phone is locked, until you pause it." })
  ] });
}

// src/projects.module.css
var list5 = "projects_list";
var item2 = "projects_item";
var link3 = "projects_link";

// src/projects.tsx
function Projects({ onNotPaired }) {
  const [connection, heard] = useLive(null, onNotPaired);
  const { projects } = heard;
  const [kind3, text2] = status(connection, heard);
  return /* @__PURE__ */ a3("main", { children: [
    /* @__PURE__ */ a3("h1", { children: "Choreographer" }),
    /* @__PURE__ */ a3("p", { class: COLORS[kind3], role: "status", children: text2 }),
    projects?.length === 0 && /* @__PURE__ */ a3("p", { children: "No projects yet." }),
    /* @__PURE__ */ a3("ul", { class: `${list5} ${kind3 === "good" ? "" : old}`, children: projects?.map((project) => /* @__PURE__ */ a3(ProjectItem, { project }, project.id)) })
  ] });
}
function ProjectItem({ project }) {
  const [kind3, state3] = STATES[project.state];
  return /* @__PURE__ */ a3("li", { class: item2, children: /* @__PURE__ */ a3(PageLink, { class: link3, to: { project: project.id }, children: [
    /* @__PURE__ */ a3("h2", { children: nameOf(project) }),
    /* @__PURE__ */ a3("p", { class: COLORS[kind3], children: [
      state3,
      ", ",
      project.runs,
      " of ",
      project.max_workers,
      " workers"
    ] }),
    /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: project.path }),
    project.problem && /* @__PURE__ */ a3("p", { class: COLORS.bad, children: project.problem })
  ] }) });
}

// src/app.tsx
function App() {
  const [paired, setPaired] = s2(isPaired);
  const route = useRoute();
  const { project } = route;
  if (!paired) return /* @__PURE__ */ a3(Pairing, { onPaired: () => setPaired(true) });
  const onNotPaired = () => setPaired(false);
  return project === void 0 ? /* @__PURE__ */ a3(Projects, { onNotPaired }) : /* @__PURE__ */ a3(ProjectPage, { id: project, route, onNotPaired }, project);
}
J(/* @__PURE__ */ a3(App, {}), document.body);
