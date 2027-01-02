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
function M() {
  return { current: null };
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
  var s3, h3, v3, d3, _3, g3, k2, b = i3.__k || y;
  for (w(t3) || (t3 = [t3]), l3 = H(r3, t3, b, l3, g3 = t3.length), s3 = 0; s3 < g3; s3++) null != (v3 = r3.__k[s3]) && (h3 = ~v3.__i && b[v3.__i] || p, v3.__i = s3, k2 = N(n2, v3, h3, f4, u3, o4, e3, l3, c3, a4), d3 = v3.__e, (h3.ref != v3.ref || 8 & h3.__u) && (h3.ref && E(h3.ref, null, v3, h3), v3.ref && a4.push(v3.ref, v3.__c || d3, v3)), _3 = _3 || d3, !(4 & v3.__u) || v3.__v && l3 && l3 == h3.__e && "function" == typeof v3.type ? "function" == typeof v3.type && void 0 !== k2 ? l3 = k2 : d3 && (l3 = d3.nextSibling) : l3 = I(v3, l3, n2, !h3.__v), h3.__ && (h3.__ = h3.__e = null), v3.__u &= -21);
  return r3.__e = _3, l3;
}
function H(n2, t3, r3, i3, f4) {
  var u3, o4, e3, l3, c3, a4, s3, p3, y3, v3 = r3.length, d3 = v3, _3 = 0, g3 = 0, k2 = n2.__k = Array(f4);
  for (u3 = 0; u3 < f4; u3++) null != (o4 = t3[u3]) && "boolean" != typeof o4 && "function" != typeof o4 ? ("object" != typeof o4 || o4.constructor === String ? o4 = k2[u3] = m(null, o4) : w(o4) ? o4 = k2[u3] = m($, { children: o4 }) : o4.constructor === h && o4.__b ? o4 = k2[u3] = m(o4.type, o4.props, o4.key, o4.ref, o4.__v) : k2[u3] = o4, l3 = u3 + _3, o4.__ = n2, o4.__b = n2.__b + 1, e3 = null, ~(c3 = o4.__i = A(o4, r3, l3, d3)) && (d3--, (e3 = r3[c3]) && (e3.__u |= 2)), e3 && e3.__v ? (o4.__u |= 16, c3 == l3 - 1 ? _3-- : c3 == l3 + 1 ? _3++ : c3 != l3 && (c3 > l3 ? _3-- : _3++, g3 = 1)) : (~c3 || (f4 > v3 ? _3-- : f4 < v3 && _3++), "function" != typeof o4.type && (o4.__u |= 4))) : k2[u3] = null;
  if (g3) {
    for (a4 = [], s3 = [], u3 = 0; u3 < f4; u3++) if ((o4 = k2[u3]) && 16 & o4.__u) {
      for (_3 = 0, p3 = a4.length; _3 < p3; ) a4[y3 = _3 + p3 >> 1] < o4.__i ? _3 = y3 + 1 : p3 = y3;
      a4[_3] = o4.__i, s3[u3] = _3 + 1;
    }
    for (_3 = a4.length; u3--; ) s3[u3] && (s3[u3] == _3 ? _3-- : k2[u3].__u |= 4);
  }
  if (d3) for (u3 = 0; u3 < v3; u3++) !(e3 = r3[u3]) || 2 & e3.__u || (e3.__e == i3 && (i3 = S(e3)), F(e3, e3));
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
  var s3, p3, v3, w2, d3, k2, b, m3, M2, C3, j3, H2, I2, q, A3, O3, P3, T3, N2 = r3.type;
  if (r3.constructor !== h) return null;
  128 & i3.__u && (c3 = 32 & i3.__u, s3 = i3.__c.__z) && (r3.__u |= c3, p3 = o4 = [], 8 == s3.nodeType ? l3 = V(s3, o4) : o4.push(s3), l3 = o4[0] || l3), (s3 = n.__b) && s3(r3);
  n: if ("function" == typeof N2) {
    v3 = e3.length;
    try {
      if (m3 = r3.props, M2 = (s3 = N2.prototype) && s3.render, C3 = (s3 = N2.contextType) && f4[s3.__c], j3 = s3 ? C3 ? C3.props.value : s3.__ : f4, (w2 = i3.__c) ? (r3.__c = w2, 2 & w2.__g && (w2.__g |= 1)) : (M2 ? r3.__c = w2 = new N2(m3, j3) : (r3.__c = w2 = new x(m3, j3), w2.constructor = N2, w2.render = G), C3 && C3.sub(w2), w2.state || (w2.state = {}), w2.__n = f4, w2.__g |= 8, w2.__h = [], w2.__k = []), M2 && (w2.__s || (w2.__s = w2.state), N2.getDerivedStateFromProps && (w2.__s == w2.state && (w2.__s = _({}, w2.__s)), _(w2.__s, N2.getDerivedStateFromProps(m3, w2.__s)))), d3 = w2.props, k2 = w2.state, w2.__v = r3, i3.__c) {
        if (m3 !== d3 && M2 && !N2.getDerivedStateFromProps && w2.componentWillReceiveProps && w2.componentWillReceiveProps(m3, j3), r3.__v == i3.__v && !(8 & w2.__g) || !(4 & w2.__g) && w2.shouldComponentUpdate && false === w2.shouldComponentUpdate(m3, w2.__s, j3)) {
          r3.__v != i3.__v && (w2.props = m3, w2.state = w2.__s, w2.__g &= -9), r3.__e = i3.__e, r3.__k = i3.__k, r3.__k.some(function(n2) {
            n2 && (n2.__ = r3);
          }), y.push.apply(w2.__h, w2.__k), w2.__k = [], w2.__h.length && e3.push(w2), l3 = S(i3);
          break n;
        }
        w2.componentWillUpdate && w2.componentWillUpdate(m3, w2.__s, j3), M2 && w2.componentDidUpdate && w2.__h.push(function() {
          w2.componentDidUpdate(d3, k2, b);
        });
      } else M2 && !N2.getDerivedStateFromProps && w2.componentWillMount && w2.componentWillMount(), M2 && w2.componentDidMount && w2.__h.push(w2.componentDidMount);
      w2.context = j3, w2.props = m3, w2.__P = t3, w2.__g &= -5, H2 = n.__r, I2 = M2 ? 1 : 25;
      do {
        w2.__g &= -9, H2 && H2(r3), s3 = w2.render(w2.props, w2.state = w2.__s, w2.context);
      } while (8 & w2.__g && --I2);
      M2 && (y.push.apply(w2.__h, w2.__k), w2.__k = []), w2.state = w2.__s, w2.getChildContext && (f4 = _({}, f4, w2.getChildContext())), M2 && i3.__c && w2.getSnapshotBeforeUpdate && (b = w2.getSnapshotBeforeUpdate(d3, k2)), q = s3 && s3.type === $ && null == s3.key ? s3.props.children : s3, m3.__P && (s3 = l3, u3 = (t3 = m3.__P).namespaceURI, c3 = o4 = null, i3.props && i3.props.__P != t3 && (i3.__k.some(function(n2) {
        n2 && F(n2, n2);
      }), i3.__k = null), l3 = i3.__k && S(i3, 0)), l3 = L(t3, q, r3, i3, f4, u3, o4, e3, l3, c3, a4), m3.__P && (r3.__e = null, l3 = s3), r3.__u &= -161, p3 && p3.some(g), w2.__h.length && e3.push(w2), 1 & w2.__g && (w2.__g &= -4);
    } catch (t4) {
      if (e3.length = v3, r3.__v = null, c3 || o4) if (t4 && t4.then) {
        if (r3.__u |= 128 | c3, o4) {
          for (~(P3 = o4.indexOf(l3 || void 0)) || (P3 = o4.length); (T3 = o4[P3 - 1]) && 8 == T3.nodeType; ) P3--;
          for (; P3 < o4.length; P3++) if (T3 = o4[P3]) if (o4[P3] = null, A3) {
            if (T3 == O3) break;
          } else {
            if (8 != T3.nodeType) break;
            T3.data.startsWith("$s") && (O3 = V(A3 = T3));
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
  var s3, h3, y3, w2, _3, k2, b, m3, M2 = i3.props || p, $2 = r3.props, x3 = r3.type;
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
    if (a4 = "template" == x3 && t3.content || t3, o4 = "textarea" == x3 && null != $2.defaultValue ? null : o4 && d.call(a4.childNodes), !l3 && o4) for (M2 = {}, s3 = 0; s3 < t3.attributes.length; s3++) M2[(_3 = t3.attributes[s3]).name] = _3.value;
    for (s3 in M2) _3 = M2[s3], "dangerouslySetInnerHTML" == s3 ? y3 = _3 : "children" == s3 || s3 in $2 || "value" == s3 && "defaultValue" in $2 || "checked" == s3 && "defaultChecked" in $2 || P(t3, s3, null, _3, u3);
    for (s3 in $2) _3 = $2[s3], "children" == s3 ? w2 = _3 : "dangerouslySetInnerHTML" == s3 ? h3 = _3 : "value" == s3 ? k2 = _3 : "checked" == s3 ? b = _3 : l3 && "function" != typeof _3 || M2[s3] === _3 || P(t3, s3, _3, M2[s3], u3);
    h3 ? (l3 || y3 && (h3.__html == y3.__html || h3.__html == t3.innerHTML) || (t3.innerHTML = h3.__html), r3.__k = []) : (y3 && (t3.textContent = ""), ("foreignObject" == x3 || "http://www.w3.org/1998/Math/MathML" == u3 && v.test(x3)) && (u3 = "http://www.w3.org/1999/xhtml"), L(a4, w2, r3, i3, f4, u3, o4, e3, o4 ? o4[0] : i3.__k && S(i3, 0), l3, c3), o4 && o4.some(g)), l3 && "textarea" != x3 || (s3 = "value", "progress" == x3 && null == k2 ? t3.removeAttribute(s3) : null == k2 || k2 === t3[s3] && ("progress" != x3 || k2) || P(t3, s3, k2, M2[s3], u3), s3 = "checked", null != b && b != t3[s3] && P(t3, s3, b, M2[s3], u3));
  } else M2 === $2 || l3 && t3.data == $2 || (t3.data = $2);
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
function Q(n2) {
  function t3(n3) {
    var r3, i3;
    return this.getChildContext || (r3 = /* @__PURE__ */ new Set(), (i3 = {})[t3.__c] = this, this.getChildContext = function() {
      return i3;
    }, this.shouldComponentUpdate = function(n4) {
      this.props.value != n4.value && r3.forEach(function(n5) {
        n5.__g |= 4, C(n5);
      });
    }, this.sub = function(n4) {
      r3.add(n4);
      var t4 = n4.componentWillUnmount;
      n4.componentWillUnmount = function() {
        r3.delete(n4), t4 && t4.call(n4);
      };
    }), n3.children;
  }
  return t3.__c = "__cC" + s++, t3.__ = n2, t3.Provider = (t3.Consumer = function(n3, t4) {
    return n3.children(t4);
  }).contextType = t3, t3;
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
function d2(n2, t3) {
  var u3 = m2(4);
  !e2.__s && C2(u3.__H, t3) && (u3.__P = false, u3.__ = n2, u3.u = t3, r2.__h.push(u3));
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
function F2(n2, t3) {
  return i2 = 8, A2(function() {
    return n2;
  }, t3);
}
function T2(n2) {
  var t3 = r2.context[n2.__c], u3 = m2(9);
  return u3.c = n2, t3 ? (null == u3.__ && (u3.__ = true, t3.sub(r2)), t3.props.value) : n2.__;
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

// ../../choreographer-texts/texts.json
var texts_default = {
  windows: {
    unsent_text: { tui: "unsent text" }
  },
  status: {
    needs_you: { tui: "NEEDS YOU" },
    now: "NOW",
    read_before_allowing: { tui: "You can allow the commands when you have read them all." },
    connecting: { tui: "connecting to the daemon..." },
    daemon_stopped: { tui: "the daemon was stopped" },
    allow_commands: { tui: "! Allow commands, see below", web: "Allow commands" },
    mistake_in_settings: { tui: "! Mistake in the settings, see below", web: "Mistake in the settings" },
    problem: { tui: "! Problem, see below", web: "Problem" },
    nothing_needed: { tui: "Nothing right now." },
    no_daemon: { tui: "Unknown without the daemon." },
    allow_button: { tui: "allow these commands" },
    read_on_button: { tui: "read more" },
    find_button: { tui: "find" },
    try_now_button: { tui: "try now" },
    allow_in_tui: { web: "This project has commands that you have not allowed. You can allow them in the TUI." }
  },
  paused: {
    stopping: { tui: "Everything is being stopped, and the work is kept." },
    stopped: { tui: "Everything was stopped, and the work is kept." },
    stopped_short: { tui: "The work is kept." },
    planner_finishes: { tui: "Nothing new starts, and the planner answers no new messages." },
    planner_and_architect_wait: { tui: "Nothing new starts, and the planner and the architect do not answer." },
    planner_waits: { tui: "Nothing new starts, and the planner does not answer." },
    planner_waits_short: { tui: "Nothing starts, the planner does not answer." },
    nothing_starts: { tui: "Nothing new starts." },
    resume_button: { tui: "resume" },
    answered_later: { tui: "Answered later." }
  },
  idle: {
    nothing_runs: "Nothing runs.",
    needs_you: { tui: "Nothing runs: everything waits for you." },
    other_projects: { tui: "Nothing runs: other projects use all workers." },
    limit: { tui: "Nothing runs: a usage limit is reached. Press R to try now." },
    starts_soon: { tui: "Nothing runs yet. The next work waits for a free worker." },
    merges_next: { tui: "Nothing runs yet. Approved work is merged next." },
    needs_decision: { tui: "Nothing runs: everything waits for you. Press o." },
    no_instructions: { tui: "Nothing runs: no task has instructions yet. Press m and ask the planner." },
    on_hold: { tui: "Nothing runs: all open tasks are on hold. Select one and press H to release it." },
    paused: { tui: "Nothing runs: all open work is paused. Select one and press H to resume it." },
    paused_or_on_hold: { tui: "Nothing runs: all open work is paused or on hold. Select one and press H." },
    ask_planner: { tui: "Nothing runs. Press m and ask the planner how to go on." },
    no_work: { tui: "Nothing runs: there is no work yet. Press m and say what you want." },
    all_done: { tui: "Nothing runs: all tasks are done. Press m to plan more." }
  },
  instructions: {
    missing: { tui: "No AGENTS.md: agents have to explore the code for each task." },
    missing_short: { tui: "No AGENTS.md: agents explore the code each time." },
    missing_shortest: { tui: "No AGENTS.md" },
    ask_button: { tui: "ask the planner" },
    hide_button: { tui: "do not show again" }
  },
  opening: {
    title: { tui: "This directory cannot be opened" },
    run_commands: { tui: "Run the commands in another terminal, in this directory. Then try again here." },
    try_again: { tui: "try again" },
    trying: { tui: "Trying again..." }
  },
  plan: {
    empty: { tui: "There are no tasks yet. Press m and tell the planner what you want.", web: "There are no tasks yet." },
    empty_with_proposal: { tui: "The planner proposes tasks. Press o to read the proposal and to decide." },
    without_milestone: "Without a milestone",
    tasks: "Tasks",
    other_work: "Other work",
    stopped: { web: "The project is stopped. Start it to see its tasks." },
    proposed: { web: "Proposed" }
  },
  task: {
    no_reason: { tui: "No reason given." },
    how_to_release: { tui: "It starts only after it is released with H." },
    on_hold: { tui: "On hold" },
    how_to_resume: { tui: "The worker goes on only after you resume it with H." },
    paused: { tui: "Paused" },
    starts: { tui: "Starts" },
    description: "Description",
    images_reach_worker: { tui: "The worker sees changes here in its next turn." },
    images: "Images",
    likely_changes: { tui: "Files likely to change" },
    instructions: "Instructions",
    no_instructions: { tui: "The planner writes them shortly before the task starts." },
    agent_review: { tui: "An agent reviews the work." },
    same_code: { tui: "Both change the same code." },
    image: { web: "Image" }
  },
  models: {
    default: { tui: "default" },
    about_default: { tui: "The setting for workers" },
    title: { tui: "Which model works on this task?" }
  },
  proposal: {
    only_removed: "Nothing new. Something was removed or moved.",
    stopped: { web: "The project is stopped. Start it to decide about its plan." },
    title: { web: "New plan" },
    not_here: { web: "Loading the new plan..." },
    plan_changed: { web: "This proposal has changed. The new version is above. Read it before you accept." },
    added: { web: "Added" },
    changed: { web: "Changed" },
    removed: { web: "Removed" },
    no_changes: { web: "No changes to show" }
  },
  graph: {
    drag_hint: { tui: " drag to move " },
    only_task_finished: { tui: "The only task is finished. Press d to show it." },
    hide_finished_button: { tui: "Hide finished" },
    as_text_button: { tui: "Show as text" },
    as_picture_button: { tui: "Show as picture" },
    show_panes_button: { tui: "Show panes" },
    fill_window_button: { tui: "Fill window" },
    zoom_in_button: "Zoom in",
    zoom_out_button: "Zoom out",
    show_all_button: "Show all",
    all_finished: { web: "All tasks are finished." },
    not_connected: { web: "The graph appears when the page is connected." },
    reading: { web: "Loading the graph..." },
    as_rows_button: { web: "Show as rows" },
    as_boxes_button: { web: "Show as boxes" },
    details_button: { web: "Details ›" }
  },
  board: {
    closed_column: { tui: "Click to open" },
    not_in_plan: "Not in the plan",
    close_hint: { tui: "close board" },
    change_order_hint: { tui: "change order" },
    reading: { web: "Loading the board..." },
    not_connected: { web: "The board appears when the page is connected." },
    columns: { web: "Columns" }
  },
  details: {
    select_task: { tui: "Select a task in the list to see its details." },
    reading_changes: { tui: "Loading the changes... If this takes long, press enter to try again.", web: "Loading the changes..." },
    activity: { tui: "Activity of the project" },
    decision_of_worker: "Decision of the worker",
    suggestions: "Suggestions for the documentation",
    stopped: { web: "The project is stopped. Start it to see the progress of this task." },
    task_changed: { web: "This task was changed while you were reading. You see its newest text." },
    title: { web: "Task" },
    not_here: { web: "Loading the task..." },
    overview_tab: { web: "Overview" },
    why_it_failed: { web: "Why it failed" },
    summary: { web: "Summary" },
    task_title: { web: "Title" },
    work_tab: { web: "Work" },
    reading: { web: "Loading the details..." },
    label: { web: "Details of the task" },
    look_at_approach_button: { web: "Look at the approach" },
    review_button: { web: "Review" },
    try_again_or_cancel_button: { web: "Try again or cancel" },
    decide_in_tui: { web: "You can only decide this in the TUI." },
    model: { web: "Model" },
    task_gone: { web: "This task is not in the plan of the open project any more." }
  },
  output: {
    see_instructions: { tui: "Press v until you see the instructions." },
    empty_queued: { tui: "There is no output yet, because no worker has started." },
    empty_finished: "There is no output.",
    empty: "There is no output yet. It appears here as soon as the agent does something.",
    show_button: { tui: "show" },
    show_less_button: { tui: "show less" },
    finding: { tui: "Finding" },
    progress: { tui: "Progress" },
    steps: "Steps",
    maybe_others: "Another command may have changed these files",
    unfinished_call: { tui: "Not finished, because the run ended first" },
    images: "Images",
    not_allowed: { web: "Not allowed" },
    used_on: { web: "Used on" },
    text: { web: "Output" },
    end_of_text: { web: "End of the output" },
    newest: { web: "Newest output" },
    last: { web: "Last output" },
    to_newest_button: { web: "↓ Newest" },
    reading: { web: "Loading the output..." },
    not_connected: { web: "The output cannot be loaded now." },
    trying_again: { web: "The output could not be loaded. Trying again..." },
    reading_earlier: { web: "Loading earlier entries..." },
    show_earlier_button: { web: "Show earlier entries" },
    entry_gone: { web: "This entry is no longer available." },
    reading_entry: { web: "Loading..." },
    entry_not_connected: { web: "This cannot be loaded now." },
    fold_button: { web: "− Show less" },
    unfold_button: { web: "+ Show all of it" },
    new_file: { web: "New file" },
    deleted_file: { web: "Deleted" },
    changed_file: { web: "Changed" }
  },
  progress: {
    notes: { tui: "Notes, newest first" }
  },
  so_far: {
    new: { tui: "new since you last looked" },
    paused: { tui: "The work is paused. It goes on only after you press H." },
    prepares_approach: { tui: "The worker prepares its approach and changes nothing yet." },
    works: { tui: "The worker is still working on it." },
    approach_waits: { tui: "The worker waits for your decision about its approach." },
    question_waits: { tui: "The worker waits for an answer." },
    in_review: { tui: "The worker is done, and an agent reviews it." },
    failed: { tui: "The work has failed and does not go on by itself." },
    waits_for_turn: { tui: "The worker goes on when it is its turn." },
    reading: { tui: "Loading the changes..." },
    empty: { tui: "No changes yet." }
  },
  approach: {
    comment_of_agent: { tui: "Its comment" },
    answers_of_agent: { tui: "Its answers" },
    your_comment: { tui: "Your comment" },
    your_answers: { tui: "Your answers" },
    comment: { tui: "Comment" },
    answers: { tui: "Answers" },
    approved: { tui: "This approach was approved." },
    question: { tui: "Its question" },
    questions: { tui: "Its questions" },
    stopped: { web: "The project is stopped. Start it to decide about this approach." },
    title: { web: "Approach" },
    not_here: { web: "Loading the approach..." },
    answers_are_sent: { web: "The answers that you have chosen are sent, too." },
    what_has_to_differ: { web: "What has to be different? The worker then hands in a new version." }
  },
  question_pane: {
    planner_first: { tui: "The planner looks at this first, but you can answer too." },
    left_to_you: "The architect leaves this to you",
    stopped: { web: "The project is stopped. Start it to answer its questions." },
    title: { web: "Question" },
    not_here: { web: "Loading the question..." }
  },
  recommendations: {
    why: "Why",
    you_decide: "Nothing is decided yet. You decide."
  },
  answering: {
    unfinished_comment: { tui: "You have not finished your comment." },
    unfinished_answer: { tui: "You have not finished your answer." },
    check_title: { tui: "Your answers" },
    check_and_approve: { tui: "Check them, then approve with them." },
    check_and_send: { tui: "Check them, then send them together." },
    check_tab: { tui: "Check" },
    can_choose_several: "You can choose several.",
    own_answer: "Write my own answer",
    not_answered: { tui: "Not answered yet" },
    close_button: { tui: "Close" },
    check_button: { tui: "Check your answers" },
    approve_with_answers_button: { tui: "Approve with these answers" },
    send_all_button: { tui: "Send all answers" },
    go_to_missing_button: { tui: "Go to the missing answer" },
    write_button: { tui: "Write" },
    approve_with_answer_button: { tui: "Approve with this answer" },
    send_button: "Send",
    next_button: { tui: "Next" },
    switch_button: { tui: "Select or unselect" },
    comment_button: { tui: "Comment" },
    edit_comment_button: { tui: "Edit comment" },
    back_button: { tui: "Back" },
    leave_button: { tui: "Leave" },
    own_answer_label: { web: "My own answer" },
    optional_comment: { web: "Comment (optional)" },
    write_answer: { web: "Write an answer." }
  },
  review: {
    top: { tui: "Summary and checks" },
    files_button: { tui: "files" },
    more_in_output: { tui: "The Output view shows all of it." },
    title: { web: "Review" },
    not_here: { web: "Loading the review..." },
    add_comment_button: { web: "Add" },
    change_comment_button: { web: "Change" },
    read_new_version_button: { web: "Read the new version" },
    comments_on_last_version: { web: "Comments on the previous version" },
    comments_are_sent: { web: "They are sent with the others." },
    comments_not_shown: { web: "Their lines are not shown here. They are sent with the others." },
    changes: { web: "Changes" },
    tasks: { web: "Tasks" },
    messages_to_worker: { web: "Messages that the worker has read" },
    checks: { web: "Checks" },
    fewer_images_button: { web: "Show fewer" },
    all_changes: { web: "All changes" },
    new_changes: { web: "New since your review" },
    which_changes: { web: "Which changes to show" },
    reading_new_changes: { web: "Loading the new changes..." },
    no_new_changes: { web: "Nothing has changed since your review." },
    your_comment: { web: "Your comment:" },
    older_comment: { web: "You wrote this for an earlier version. Read it again." },
    approve_all: { web: "You approve all changes, also those that are not shown here." },
    unsent_comment: { web: "You have an unsent comment. Send it, or remove it to approve." },
    work_changed: { web: "The work has changed since you read it. Nothing was sent." },
    line_gone: { web: "A comment is on a line that does not exist. Nothing was sent." }
  },
  files: {
    title: { tui: "Files" },
    more_lines: { web: "More lines follow..." },
    how_to_show: { web: "How to show this file" },
    formatted_button: { web: "Formatted" },
    picture_button: { web: "Picture" },
    source_button: { web: "Source" },
    show_all_button: { web: "Show all files" },
    empty_file: { web: "This file is empty." },
    too_large: { web: "This file is too large to show." },
    binary: { web: "This file is neither text nor an image." },
    missing: { web: "This file is not on the branch choreographer/integration, or not any more." },
    back_button: { web: "Back to all files" },
    only_merged: { web: "Only merged work, without the changes under review." },
    no_branch: { web: "The files appear here after the first merged work." },
    ask_planner_button: { web: "Ask the planner" },
    stopped: { web: "This project is stopped. Start it to see its files." },
    tree_button: { web: "Tree" },
    columns_button: { web: "Columns" },
    find_button: { web: "Find files" },
    clear_button: { web: "Clear" },
    found: { web: "Found files" },
    nothing_found: { web: "No files found." }
  },
  ready: {
    promote_button: { tui: "Promote" },
    nothing_left: { tui: "The main branch has all merged work." },
    no_daemon: { tui: "There is no connection to the daemon, so you cannot promote now." },
    promoting: { tui: "Promoting..." },
    title: { tui: "Ready for main" },
    open_hint: { tui: "open the task" }
  },
  find: {
    title: { tui: "Find" },
    about_empty: { tui: "Last opened tasks, then running and next ones. Type a number or words" },
    about_states: { tui: "You can also type a state: running, next, on hold, paused, review, failed, merged" },
    empty: { tui: "Nothing runs or comes next. Type to find other tasks and texts" },
    searching: { tui: "No tasks found. Searching all other texts..." },
    nothing_found: { tui: "Nothing found. Try fewer letters" }
  },
  themes: {
    few_colors: { tui: "Themes need 24-bit colors. This terminal shows fewer, so all of them look the same here." },
    unknown_background: { tui: "The terminal does not tell its background, so the dark theme is used." },
    title: { tui: "Themes" },
    follow_button: { tui: "Follow light and dark" },
    use_hint: { tui: "use" },
    copy_hint: { tui: "copy" }
  },
  decisions: {
    mark_all_as_read: "Mark all as read",
    mark_all_as_read_hint: { tui: "mark all as read" },
    tab: "Decisions",
    window: { tui: "Connected agents", web: "Decisions of connected agents" },
    reading: "Loading the decisions...",
    loading_older: "Loading older ones...",
    empty: "Connected agents have decided nothing yet. If you allow them to answer questions, to approve approaches or to review finished work, you see here what they decided and why.",
    back_to_list_hint: { tui: "back to the list" },
    mark_as_read_hint: { tui: "mark as read" },
    unnamed_agent: { tui: "Connected agent" },
    of_planner: "Question from the planner",
    approved_work: "Approved the finished work",
    asked_for_changes: "Requested changes to the finished work",
    go_to_task: { tui: "Go to task" },
    go_to_idea: { tui: "Go to idea" },
    go_to_question: { tui: "Go to question" },
    mark_as_read: "Mark as read",
    decision: { tui: "Decision" },
    comment: "Comment",
    changes: "Changes",
    question: "Question",
    answer: "Answer",
    questions: "Questions",
    answers: "Answers",
    reason: "Reason",
    tab_hint: { tui: "decisions" },
    stopped: { web: "The project is stopped. Start it to see the decisions." },
    new: { web: "● New" },
    show_older_button: { web: "Show older ones" }
  },
  permissions: {
    tab: { tui: "Permissions" },
    asked_short: { tui: "Agents ask for permissions." },
    how_to_request: { tui: "To request it, put this under [mcp] in choreographer.toml:" },
    is_requested: { tui: "It applies only after you confirm it." },
    is_confirmed: { tui: "It applies until you revoke it, or the file no longer asks." },
    about: { tui: "What your own Claude Code or Codex sessions may do in this project. A permission applies to every connected agent, because their names cannot be verified." },
    mistake: { tui: "choreographer.toml has a mistake, so no permission applies now. Those that you confirmed apply again as soon as the file is correct." },
    look_button: { tui: "show" },
    confirm_button: { tui: "Confirm" },
    revoke_button: { tui: "Revoke" },
    answer_worker_questions: { tui: "Answer what a worker asks, once the question was passed on to you. The questions of an approach are not included." },
    answer_planner_questions: { tui: "Answer what the planner asks you." },
    answer_idea_questions: { tui: "Answer what comes up while you discuss an idea." },
    approve_approaches: { tui: "Approve an approach or ask for changes, and answer its questions." },
    message_workers: { tui: "Write to a worker. Its messages are advice and decide nothing." },
    message_ideas: { tui: "Write to the agent of an idea, also about its draft. This is advice and decides nothing." },
    retry_and_cancel_work: { tui: "Try failed work again, which costs tokens, and cancel work, which also removes the instructions of its task." },
    recommend_work_decisions: { tui: "Tell you whether it would approve finished work or ask for changes. You decide." },
    request_work_changes: { tui: "Ask the worker for changes to finished work, which costs tokens. After a few times in a row, only you can send it back." },
    approve_work: { tui: "Approve work in your place, which is then merged. All checks must have passed, and work that [review] reserves for you stays with you. If you loosen those rules or change checks, you confirm this again." },
    confirm_hint: { tui: "confirm" },
    revoke_hint: { tui: "revoke" },
    yes_button: { tui: "Yes, confirm" },
    no_button: { tui: "No" }
  },
  usage: {
    by_kind: "By kind",
    context_column: { tui: "Largest context" },
    loading: { tui: "Loading the numbers…" },
    empty: "No agent has run yet. After the first run, you see here what tokens were used for.",
    empty_period: "No agent ran in this time.",
    tokens_hint: { tui: "tokens" },
    dollars_hint: { tui: "dollars" },
    other_session_hint: { tui: "other session" },
    context_hint: { tui: "what fills the context" },
    exact_numbers_hint: { tui: "exact numbers" },
    milestones_hint: { tui: "milestones" },
    tasks_hint: { tui: "tasks" },
    map_hint: { tui: "map" },
    list_hint: { tui: "list" },
    title: "Usage",
    today_tab: "Today",
    week_tab: "7 days",
    all_tab: "All",
    tokens_button: "Tokens",
    dollars_button: "Dollars",
    cached_included_button: { tui: "Cached included" },
    include_cached_button: { tui: "Include cached" },
    tasks_tab: "Tasks",
    milestones_tab: "Milestones",
    list_tab: { tui: "List" },
    map_tab: { tui: "Map" },
    over_time_with_cached: { tui: "Over time, with cached" },
    over_time: "Over time",
    no_room_for_map: { tui: "Make the terminal larger to see the map." },
    for_work: { tui: "Work" },
    for_review: { tui: "Review" },
    for_check: { tui: "Check" },
    for_merge: { tui: "Merge" },
    for_planning: { tui: "Planning" },
    for_handover: { tui: "Handover" },
    for_architect: { tui: "Architect" },
    context_button: { tui: "What fills the context" },
    empty_runs: { tui: "Nothing in this time." },
    cost_column: { tui: "Cost" },
    new_column: { tui: "New" },
    output_column: { tui: "Output" },
    cached_column: { tui: "Cached" },
    purpose_column: { tui: "For" },
    model_column: { tui: "Model" },
    started_column: { tui: "Started" },
    time_column: { tui: "Time" },
    steps_column: { tui: "Steps" },
    context_column_short: { tui: "Context" },
    older_numbers: { web: "The newest numbers could not be loaded, so these are older." },
    not_read: { web: "The numbers could not be loaded." },
    period: { web: "Period" },
    unit: { web: "Unit" },
    about_graphs: { web: "The graphs show new context and output, without cached tokens." },
    most: { web: "Highest usage" },
    rows: { web: "Rows" },
    no_column: { web: "No column is chosen" },
    choose_column: { web: "Tap a column for its exact numbers." }
  },
  context: {
    about_not_visible: { tui: "Not visible: thoughts, and later messages to the agent" },
    empty: { tui: "No agent has worked on this yet." },
    reading: { tui: "Loading what the agent did…" },
    estimated: { tui: "~ estimated from the length of the text" },
    later_button: { tui: "Later" },
    earlier_button: { tui: "Earlier" },
    size_unknown: { tui: "The agent did not report the size. These are only the parts that are visible." },
    compacted_once: { tui: "Compacted once. This shows the context since then" },
    incomplete: { tui: "Some of the output is missing, so parts can be missing or too small" },
    instructions: { tui: "Instructions" },
    summary: { tui: "Summary" },
    files: { tui: "Files read" },
    commands: { tui: "Output of commands" },
    tools: { tui: "Other tools" },
    own_text: { tui: "Agent's own text" },
    not_visible: { tui: "Not visible" },
    largest_items: { tui: "Largest items" }
  },
  ideas: {
    empty_new: "What do you have in mind? Describe your idea and we will come up with a proposal.",
    unsent_answer: { tui: "Your answer is not sent" },
    answering: { tui: "Your answer" },
    answer_button: "Answer",
    dismiss_button: { tui: "Dismiss" },
    more_in_answer: { tui: "… Press Answer to see it all" },
    decide_rest_hint: { tui: "let the agent decide" },
    next_question_hint: { tui: "next" },
    next_task_hint: { tui: "next task" },
    questions_tab: { tui: "Questions" },
    decisions_tab: { tui: "Decisions" },
    draft_tab: { tui: "Draft" },
    in_plan_tab: { tui: "In the plan" },
    conversation_tab: { tui: "Conversation" },
    back_button: { tui: "Back" },
    title: "Ideas",
    new_button: "New idea",
    planned_and_closed: "PLANNED AND CLOSED",
    close_idea_hint: { tui: "close idea" },
    open_again_hint: { tui: "open again" },
    new_title: "New idea",
    list_button: { tui: "Ideas" },
    write_hint: { tui: "write" },
    accept_hint: { tui: "put into the plan" },
    empty: { tui: "There are no messages." },
    loading: { tui: "Loading the conversation…" },
    is_planned: "Its tasks are in the plan.",
    is_closed: "This idea is closed.",
    open_again_button: "Open again",
    ask_for_new_draft: "Ask the agent for a new draft.",
    accept_button: "Put into the plan",
    parts: { web: "Parts of the idea" },
    stopped_deciding: { web: "The project is stopped. Start it to decide about its ideas." },
    not_in_project: { web: "This idea is not in the project." },
    no_answer: { web: "The server did not answer. Check the idea before you try again." },
    decide_rest_button: { web: "Let the agent decide" },
    sheet_title: { web: "Decisions and draft" },
    unnamed: { web: "Idea" },
    not_here: { web: "Loading the idea..." },
    close_button: { web: "Close this idea" },
    no_decisions: { web: "Nothing is decided yet." },
    stopped: { web: "This project is stopped. Start it to see its ideas." },
    open_ideas: { web: "IDEAS" },
    no_ideas: { web: "Discuss an idea with an agent before there are any tasks. Nothing changes in the plan." },
    unsent: { web: "✎ Not sent" },
    back_to_inbox_button: { web: "Back to the Inbox" },
    back_to_ideas_button: { web: "Back to all ideas" },
    maybe_arrived: { web: "It is not clear whether this was sent. If it was, the idea is in the list." }
  },
  conversation: {
    to_end_button: { tui: "To the end" },
    empty: { tui: "There is no conversation yet. Press m and tell the planner what you want to build.", web: "Tell the planner what you want to build or change, and it plans the tasks for it." },
    today: "Today",
    yesterday: "Yesterday",
    you: "You",
    planner: "Planner",
    connected_agent: "Connected agent",
    architect: "Architect",
    to_architect: "You ask the architect",
    agent_of_idea: "Agent",
    write_again_button: "Write again",
    stop_button: "Stop",
    after_failure: "Write a message to try again.",
    answer_button: "Answer",
    recommended: { web: "★ Recommended" },
    unfinished: { web: "○ Not finished" },
    maybe_arrived: { web: "It is not clear whether this was sent. If it was, it is shown here as sent." },
    closed_before_sending: { web: "The page was closed before this was sent." },
    stopped: { web: "This project is stopped. Start it to talk to the planner." },
    to_new_button: { web: "↓ New messages" },
    thinking: "Thinking",
    answered_by_agent: { web: "Answered by a connected agent" }
  },
  buttons: {
    board: "Board",
    usage: "Usage",
    focus_mode: { tui: "Focus" },
    go_to_comment: { tui: "go to it" },
    reject: "Reject",
    open_to_decide: { tui: "Open it to decide" },
    answer: "Answer",
    dismiss: "Dismiss",
    accept: "Accept",
    cancel_work: "Cancel this work",
    comment: "Comment",
    approve: "Approve",
    try_again: "Try again",
    read_changes_again: { tui: "Read them again" },
    look_at_changes: { tui: "Look at the changes" },
    request_changes: "Request changes",
    approve_anyway: "Approve anyway",
    changes_so_far: { tui: "Changes so far" },
    hand_over: "Let the architect decide",
    take_back: "Take it back",
    back: { web: "Back" },
    sending: { web: "Sending..." },
    send: { web: "Send" },
    remove: { web: "Remove" },
    read_again: { web: "Read it again" },
    close: { web: "Close" }
  },
  key_hints: {
    scroll: { tui: "scroll" },
    continue: { tui: "continue" },
    own_editor_short: { tui: "edit" },
    own_editor: { tui: "editor" },
    help: { tui: "help" },
    add: { tui: "add" },
    approve: { tui: "approve" },
    put_on_hold: { tui: "put on hold" },
    pause: { tui: "pause" },
    reject: { tui: "reject" },
    send: { tui: "send" },
    leave: { tui: "leave" },
    new_line: { tui: "new line" },
    empty: { tui: "clear" },
    add_image: { tui: "add image" },
    start_daemon: { tui: "start the daemon" },
    decide: { tui: "decide" },
    continue_message: { tui: "continue message" },
    message: { tui: "write to planner" },
    board: { tui: "board" },
    usage: { tui: "usage" },
    ideas: { tui: "ideas" },
    ideas_1_waits: { tui: "ideas: 1 waits" },
    ideas_2_wait: { tui: "ideas: 2 wait" },
    ideas_3_wait: { tui: "ideas: 3 wait" },
    ideas_many_wait: { tui: "ideas: 4+ wait" },
    continue_new_task: { tui: "continue new task" },
    new_task: { tui: "new task" },
    resume: { tui: "resume" },
    stop: { tui: "stop" },
    permissions: { tui: "permissions" },
    new_decisions: { tui: "new decisions" },
    next_pane: { tui: "next pane" },
    end_focus_mode: { tui: "end focus mode" },
    focus_mode: { tui: "focus mode" },
    next_link: { tui: "next link" },
    leave_links: { tui: "leave the links" },
    hide_finished: { tui: "hide finished" },
    show_finished: { tui: "show finished" },
    details: { tui: "details" },
    start_fresh: { tui: "start fresh" },
    more: { tui: "more" },
    try_now: { tui: "try now" },
    open_image: { tui: "open image" },
    move: { tui: "move" },
    choose: { tui: "choose" },
    keep: { tui: "keep" },
    open_task: { tui: "open task" },
    more_or_fewer: { tui: "show more/fewer" },
    remove_image: { tui: "remove image" },
    show_as_text: { tui: "show as text" },
    show_as_picture: { tui: "show as picture" },
    show_panes: { tui: "show panes" },
    fill_window: { tui: "fill window" },
    zoom: { tui: "zoom" },
    show_all: { tui: "show all" },
    model: { tui: "model" },
    no_approach_first: { tui: "skip approach" },
    approach_first: { tui: "approach first" },
    close_all: { tui: "close all output" },
    open_all: { tui: "open all output" },
    fewer_images: { tui: "fewer images" },
    all_images: { tui: "all images" },
    to_linked_task: { tui: "linked items" },
    next_view: { tui: "next view" },
    message_to_worker: { tui: "write to worker" },
    release: { tui: "release" },
    hold: { tui: "hold" },
    dissolve_group: { tui: "dissolve group" },
    put_aside: { tui: "decide later" },
    other_file: { tui: "prev/next file" },
    comment: { tui: "comment" },
    back: { tui: "back" },
    leave_list: { tui: "leave the list" },
    answer: { tui: "answer" },
    cancel: { tui: "cancel" },
    review: { tui: "review" },
    close: { tui: "close" },
    close_help: { tui: "close the help" },
    themes: { tui: "themes" },
    all_keys: { tui: "All keys" },
    close_list: { tui: "Close" },
    copy_code: { tui: "copy code" },
    open_link: { tui: "open link" },
    whole_width: { tui: "whole width" },
    go_to_it: { tui: "go to it" },
    open: { tui: "open" },
    show: { tui: "show" },
    show_fewer: { tui: "show fewer" }
  },
  text_boxes: {
    invite_idea_or_architect: "Describe your idea or ask @architect",
    invite_idea: "Describe your idea",
    invite_about_idea_or_architect: "Write about this idea or to @architect",
    invite_about_idea: "Write about this idea",
    invite_planner_or_architect: "Write to planner or @architect",
    invite_planner: "Write to the planner",
    title_for_architect: "Ask the architect",
    title_rejection: { tui: "Why do you reject this? The planner reads it", web: "Why do you reject this? The planner reads it. You can leave it empty." },
    title_new_task: { tui: "New task: title" },
    title_unsent: { tui: "Unsent message" },
    unsent_choice: { tui: "You have chosen something, but not sent it" },
    worker_paused: { tui: "It reads this when the work is resumed." },
    worker_failed: { tui: "It reads this when you try the work again." },
    worker_running: { tui: "It stops what it is doing now, reads this and goes on." },
    worker_later: { tui: "It reads this when its next turn begins." },
    too_long: { web: "This is too long to send at once. Send it in parts." },
    preparing_images: { web: "Preparing the images." },
    send_button: { web: "Send (Ctrl+Enter)" }
  },
  notices: {
    answer_first: { tui: "Please answer the question first. Any other key or click means no." },
    release_to_move: { tui: "Release to put it there. esc cancels." },
    release_for_nothing: { tui: "If you release it here, nothing changes." },
    stopping: { tui: "Stopping..." },
    keys_go_to_search: { tui: "All keys go to the search. Closing it changes nothing." },
    keys_go_to_list: { tui: "All keys go to the list. Closing it changes nothing." },
    keys_go_to_themes: { tui: "All keys go to the list. Closing it brings back your colors." },
    keys_go_to_text_box: { tui: "All keys go to the text box. It keeps your text when you leave it." },
    keys_go_to_help: { tui: "Close this list first, then use its keys." },
    work_decided: { tui: "This work does not wait for a review any more" },
    work_misfit: { tui: "This work does not fit the merged work any more and goes back to its worker" },
    pane_widest: { tui: "This pane cannot be made wider" },
    pane_narrowest: { tui: "This pane cannot be made narrower" },
    terminal_too_small: { tui: "Make the terminal larger to read this first" },
    project_commands: { tui: "choreographer.toml wants to run these commands:" },
    no_group: { tui: "Select a task that is in a group and has not started, to dissolve the group" },
    no_line_to_comment: { tui: "Move to a line of a file to comment on it" },
    send_or_drop_comments: { tui: "Press r to send your comments, or press esc to discard them" },
    unsent_about_work: { tui: "You have unsent text about this work. Send it, or clear the text box" },
    newer_work: { tui: "There is a newer version of this work" },
    task_gone: { tui: "This task is not in the plan any more" },
    task_started: { tui: "This task has started, so it cannot be put on hold any more" },
    task_on_hold: { tui: "This task is on hold already" },
    proposal_decided: { tui: "This proposal does not wait for you any more", web: "This proposal does not wait for you any more." },
    no_code: { tui: "There is no code in the conversation" },
    no_tasks: { tui: "There are no tasks yet" },
    changes_without_text: { tui: "Say what has to change" },
    changes_being_read: { tui: "The changes are still being loaded. Try again in a moment" },
    not_connected: { tui: "Not connected to the daemon" },
    comments_moved: { tui: "Your comments moved to this new version. Read them again." },
    no_editor: { tui: "No editor is set. Set EDITOR in your shell, such as export EDITOR=vim, and start choreographer again." },
    newer_approach: { tui: "There is a newer version of this approach", web: "There is a newer version of this approach." },
    approach_decided: { tui: "This approach does not wait for a decision any more", web: "This approach does not wait for a decision any more." },
    approach_unsent_comment: { tui: "You have an unsent comment on this approach. Send it, or clear the text box" },
    approach_without_text: { tui: "Say what has to be different" },
    no_task_for_approach: { tui: "Select a task that has not started, to choose whether its worker shows its approach first" },
    architect_ended: "The architect has ended already, so nothing was stopped",
    question_over: { tui: "This question does not wait for an answer any more", web: "This question does not wait for an answer any more." },
    question_new: { tui: "This has just appeared. Read it, then press enter again" },
    nothing_chosen: { tui: "Choose an answer, or write your own", web: "Choose an answer, or write your own." },
    idea_planned: { tui: "The tasks of this idea are in the plan already" },
    idea_closed_reopen: { tui: "This idea is closed. Press r to open it again" },
    idea_without_draft: { tui: "This idea has no draft yet" },
    draft_changed: { tui: "The draft has changed. Read it again before you put it into the plan", web: "The draft has changed. Read it again before you put it into the plan." },
    draft_misfit: { tui: "The draft does not fit the plan any more" },
    idea_not_open: { tui: "This idea is not open any more" },
    no_task_to_move: { tui: "Select a task that has not started, to move it" },
    chosen_task_gone: { tui: "The chosen task is not in the plan any more" },
    focus_mode_colors: { tui: "The focus mode needs a terminal with 24-bit colors" },
    idea_closed: { tui: "This idea is closed now" },
    idea_closed_write: { tui: "Press r to open this idea again, then write to it" },
    idea_without_question: { tui: "This idea has no open question" },
    idea_closed_text_kept: { tui: "This idea is closed now. Your text is kept" },
    image_for_done_task: { tui: "This task is done, so nobody would see the image" },
    no_work_at_limit: { tui: "No work waits for a limit" },
    link_gone: { tui: "This link is not visible any more" },
    no_image: { tui: "No image is visible in this pane" },
    no_link: { tui: "No link is visible in this pane" },
    no_other_models: { tui: "Your settings offer no other models" },
    no_task_for_model: { tui: "Select a task that has not started, to choose its model" },
    model_fixed: { tui: "The model of this task cannot be changed any more" },
    no_task_to_pause: { tui: "Select a task to put it on hold, or to pause its work" },
    work_paused: { tui: "This work is paused already" },
    work_not_pausable: { tui: "This work cannot be paused any more" },
    search_left_out: { tui: "Later messages are not shown here. Use the search to find them." },
    nothing_to_promote: { tui: "No merged work waits for the main branch" },
    work_finished: { tui: "This work is finished. Press x to reject it" },
    idea_gone: { tui: "This idea does not exist any more" },
    work_now_in_review: { tui: "The work was finished just now, and this is its review. Press the key again" },
    task_without_worker: { tui: "This task has not started, so it has no worker yet. Write to the planner instead" },
    no_worker_selected: { tui: "Select a task that has a worker, to write to it" }
  },
  help: {
    step_1: { tui: "Press m and tell the planner what you want to build." },
    step_2: { tui: "The planner proposes tasks. Press o to read the proposal and to decide." },
    step_3: { tui: "Workers do the tasks by themselves, each in its own copy of the project." },
    step_4: { tui: "Press o when something needs you: a question, an approach, a draft, or work to review." },
    step_5: { tui: "Press P to see what is merged, and to bring it into your main branch." },
    title: { tui: "Help" },
    steps_title: { tui: "How it works" },
    start_title: { tui: "How to start" }
  },
  help_top: {
    title: { tui: "The top of the screen" },
    label_needs_you: { tui: "NEEDS YOU" },
    needs_you: { tui: "every decision that waits for you. Click one, or press o for the first" },
    label_now: { tui: "NOW" },
    now: { tui: "what every agent does at this moment. Click one to see its task" },
    label_step: { tui: "3/6 Write tests" },
    step: { tui: "a worker is at step 3 of 6. It lists the steps itself, and they take different times" },
    label_free_worker: { tui: "1 worker free" },
    free_worker: { tui: "why no other work starts, although tasks are left" },
    label_promote: { tui: "Promote 5 tasks" },
    promote: { tui: "merged work that your main branch does not have yet. Click it, or press P" },
    label_no_agents_md: { tui: "No AGENTS.md" },
    no_agents_md: { tui: "agents have no description of the project. The planner can propose a task that writes one" },
    label_more: { tui: "+2 more" },
    more: { tui: "click to see the others. The list of tasks has them, too" }
  },
  help_deciding: {
    title: { tui: "What needs you: the colored place at the top of the details" },
    label_open_item: { tui: "▸◆ Review: ..." },
    open_item: { tui: "the open item of NEEDS YOU. The details start with the same title and color. Below it is what to do, and a button for each answer" },
    label_green: { tui: "green" },
    green: { tui: "the most likely answer. A dark red one discards something" },
    accept: { tui: "accept a proposal, answer a question, approve an approach, or approve and merge" },
    request_changes: { tui: "request changes with all your comments, comment on an approach, or try failed work again" },
    reject: { tui: "reject a proposal, or finished work, whose task is then on hold until you release it with H. Or dismiss a question of the planner without an answer" },
    cancel: { tui: "cancel work that asks, shows its approach or has failed. In a review, c comments on the line" },
    confirm: { tui: "answer a question that replaces the buttons, or that is in the middle of the screen. esc and all other keys mean no" },
    next: { tui: "after a decision, go to the next one. The message goes away when you do something else" }
  },
  help_answers: {
    title: { tui: "The list of answers to a question" },
    move: { tui: "move to an answer, or choose it by its number. A click chooses, too. Nothing is sent before you press enter" },
    switch: { tui: "switch an answer on or off, if you can choose several" },
    send: { tui: "send your answer. With several questions, go to the next one, and send all of them at the end" },
    other_question: { tui: "go back to an earlier question, or on to the next one" },
    scroll: { tui: "scroll a long question" },
    recommended: { tui: "what the worker or the planner recommends, and why" },
    advised: { tui: "what a connected agent recommends, and why. It is no answer: you decide" }
  },
  keys_now: {
    comment_on_answer: { tui: "add a comment to your answer" },
    leave_answers: { tui: "leave the list. What you have chosen stays" },
    decide: { tui: "go to what needs a decision" },
    message: { tui: "write to the planner" },
    choose_idea: { tui: "choose an idea" },
    new_idea: { tui: "begin a new idea" },
    close_board: { tui: "close the board" },
    files: { tui: "list the changed files, to jump to one" },
    answer_yourself: { tui: "answer the question yourself" },
    comment_on_line: { tui: "comment on the line of a file" },
    cancel: { tui: "cancel the work, after a question" },
    other_file: { tui: "go to the previous or next file" },
    review: { tui: "show the changes that wait for your review" },
    show_task: { tui: "show the selected task" },
    open_task: { tui: "open the task" },
    more_or_fewer: { tui: "show more or fewer of these tasks" },
    open_image: { tui: "open the image" },
    remove_image: { tui: "remove the image from the task, after a question" },
    leave_list: { tui: "leave the list of linked tasks and images" },
    put_aside: { tui: "decide later. It still waits, and o shows it again" },
    back: { tui: "go back" },
    close: { tui: "go back to the activity of the project" },
    hold: { tui: "put the task on hold, so that it does not start" },
    release: { tui: "release the task, so that it can start" },
    pause: { tui: "pause the work on the task" },
    resume: { tui: "resume the paused work on the task" },
    message_to_worker: { tui: "write to the worker" },
    dissolve_group: { tui: "dissolve the group of the task" },
    model: { tui: "choose the model for the task" },
    approach_first: { tui: "let the worker show its approach first" },
    no_approach_first: { tui: "let the worker start without showing its approach" },
    hide_finished_in_graph: { tui: "hide the finished tasks in the graph" },
    show_finished_in_graph: { tui: "show the finished tasks in the graph, too" },
    show_panes_by_graph: { tui: "show the tasks and the conversation beside the graph" },
    fill_window: { tui: "give the graph the whole window" },
    zoom: { tui: "zoom in or out" },
    show_all: { tui: "show the whole graph again" },
    next_image: { tui: "open the next image that is visible" },
    all_images: { tui: "show all images" },
    fewer_images: { tui: "show only the first row of images" },
    open_all: { tui: "open all long results and diffs" },
    close_all: { tui: "close all long results and diffs" },
    to_linked_task: { tui: "go through the linked tasks and images" },
    next_view: { tui: "show the next view" },
    show_card: { tui: "show the card in the panes, where you can decide" },
    move_on_board: { tui: "move between the cards and columns" },
    move_card: { tui: "change when the card starts, by one place" },
    open_used: { tui: "show what is behind the selected row" },
    close_usage: { tui: "close the usage" },
    exact_numbers: { tui: "choose a column of the chart to see its numbers" },
    other_session: { tui: "show the previous or the next session" },
    by_milestones: { tui: "show milestones instead of tasks" },
    by_tasks: { tui: "show tasks instead of milestones" },
    as_map: { tui: "show a map instead of the list" },
    as_list: { tui: "show the list instead of the map" },
    in_dollars: { tui: "show dollars instead of tokens" },
    in_tokens: { tui: "show tokens instead of dollars" },
    fills_context: { tui: "show what fills the context of the agent" },
    try_again: { tui: "try again to open the directory" },
    start_daemon: { tui: "start the daemon again" },
    themes: { tui: "choose the colors of the screen" },
    title_directory: { tui: "This directory" },
    title_answers: { tui: "Answers" },
    title_board: { tui: "Board" },
    title_context: { tui: "Context" },
    title_runs: { tui: "Runs" },
    title_usage: { tui: "Usage" },
    title_ideas: { tui: "Ideas" },
    allow_commands: { tui: "allow the commands of the project, once you have seen them" },
    title_tasks: { tui: "Tasks" },
    title_planner: { tui: "Planner" },
    find: { tui: "find a task or a text" },
    permissions: { tui: "see what connected agents ask for" },
    decisions: { tui: "see what connected agents decided" },
    end_focus_mode: { tui: "end the focus mode" },
    focus_mode: { tui: "dim the panes without the focus" },
    leave: { tui: "leave. Running work goes on in the background" },
    leave_review: { tui: "leave the review" },
    show_needing_task: { tui: "show the task that needs you" },
    accept: { tui: "accept the proposal, after a question" },
    reject: { tui: "reject the proposal. You can say why" },
    answer: { tui: "answer the question" },
    dismiss: { tui: "dismiss the question without an answer" },
    approve_approach: { tui: "approve the approach" },
    comment_on_approach: { tui: "comment on the approach" },
    retry: { tui: "try the failed work again" },
    approve: { tui: "approve and merge the work, after a question" },
    request_changes: { tui: "request changes, with all your comments" },
    reject_work: { tui: "reject the work. You can say why" },
    next_link: { tui: "go to the next link that is visible here" },
    stop_architect: { tui: "stop the architect, after a question" },
    hide_finished: { tui: "hide the finished tasks" },
    show_finished: { tui: "show the finished tasks" },
    select_task: { tui: "select a task" },
    go_to_task: { tui: "go to the selected task" },
    scroll_details: { tui: "scroll the details" },
    show_graph: { tui: "show the graph of the tasks" },
    new_task: { tui: "add a task yourself" },
    next_pane: { tui: "go to the next pane" },
    board: { tui: "show all tasks as a board" },
    hide_tasks: { tui: "hide the tasks" },
    move_in_changes: { tui: "move by line, or by page" },
    show_panes_by_review: { tui: "show the tasks and the conversation beside the review" },
    fill_width: { tui: "give the review the whole width" },
    scroll: { tui: "scroll" },
    way_back: { tui: "go back to the task from which you came" },
    close_graph: { tui: "close the graph" },
    scroll_conversation: { tui: "scroll the conversation" },
    newest_messages: { tui: "go to the first new message, or to the end" },
    copy_code: { tui: "copy the newest code of the conversation" },
    start_fresh: { tui: "let the planner start fresh with short notes" },
    discuss_idea: { tui: "discuss an idea before it becomes tasks" },
    hide_conversation: { tui: "hide the conversation" },
    move_to_answer: { tui: "move to an answer" },
    choose_answer: { tui: "choose an answer by its number" },
    switch_answer: { tui: "switch an answer on or off" },
    back_to_question: { tui: "go back to a question by its number" },
    approve_with_answer: { tui: "approve the approach with your answer" },
    send_answer: { tui: "send your answer" },
    next_question_in_list: { tui: "go on to the next question" },
    open_question: { tui: "go to the question that has no answer yet" },
    other_question: { tui: "go to the previous or the next question" },
    scroll_question: { tui: "scroll the question" },
    panes: { tui: "go to the tasks, the details or the planner" },
    usage: { tui: "show what tokens were used for" },
    choose_part: { tui: "choose a part of the map" },
    choose_row: { tui: "choose a row" },
    days: { tui: "show today, the last 7 days, or everything" },
    cached: { tui: "show or hide cached tokens in the charts" },
    open_idea: { tui: "open the conversation of the idea" },
    message_to_idea: { tui: "write to the agent of the idea" },
    describe_idea: { tui: "describe a new idea" },
    answer_in_idea: { tui: "answer the open question" },
    plan_idea: { tui: "put the draft into the plan, after a question" },
    decide_rest: { tui: "let the agent decide the rest, after a question" },
    close_idea: { tui: "close the idea without tasks, after a question" },
    open_idea_again: { tui: "open the idea again" },
    switch_in_idea: { tui: "switch between the conversation and the decisions" },
    next_question: { tui: "go to the next question" },
    scroll_settled: { tui: "scroll the questions and decisions" },
    back_to_panes: { tui: "go back to the panes" },
    back_to_ideas: { tui: "go back to the list of ideas" },
    take_back: { tui: "take the decision back from the architect" },
    hand_over: { tui: "let the architect decide" }
  },
  help_usage: {
    title: "Usage",
    amount: { tui: "what the agents report, not what you pay with a subscription" },
    at_least: { tui: "at least this, because some runs reported nothing" }
  },
  help_limits: {
    title: { tui: "Limits of your subscription" },
    label_five_hours: { tui: "5h: 61% left" },
    five_hours: { tui: "what is left of the limit for five hours" },
    label_seven_days: { tui: "7d: 63% left" },
    seven_days: { tui: "the same for seven days" },
    label_reset: { tui: "was reset" },
    reset: { tui: "the limit is new, and no agent has reported it yet" },
    label_age: { tui: "2 h ago" },
    age: { tui: "the last report from Claude. Your other programs use the same limits, so less can be left by now" }
  },
  help_states: {
    needs_answer: { tui: "an agent asked you something" },
    needs_approval: { tui: "the worker says what it will do, and waits for you" },
    needs_review: { tui: "finished, and you decide about it" },
    failed: { tui: "it goes on when you press r, or ends with c" },
    working: { tui: "a worker is on it" },
    prepares_approach: { tui: "the worker reads, and then shows you what it will do" },
    resolves_conflicts: { tui: "other merged work changed the same places, so its worker adapts it" },
    fixes_checks_after_merge: { tui: "a check fails together with other merged work" },
    fixes_check: { tui: "a check fails on the finished work itself" },
    asks_planner: { tui: "the planner looks at a question first, but you can answer too" },
    architect_decides: { tui: "you left a question to the architect. J takes it back, and you can answer, too" },
    agent_reviews: { tui: "another agent reads the changes" },
    merging: { tui: "it becomes part of choreographer/integration" },
    on_hold: { tui: "it starts only after somebody releases it with H" },
    work_paused: { tui: "the worker goes on only after you press H" },
    work_pausing: { tui: "the worker stops in a moment" },
    behind_hold: { tui: "it cannot start before that one is released and done" },
    blocked: { tui: "it needs their results" },
    held_back: { tui: "both would change the same files" },
    needs_instructions: { tui: "the planner writes them shortly before the task starts" },
    planner_prepares: { tui: "the planner writes the instructions now" },
    waits_for_worker: { tui: "it starts when a worker is free" },
    waits_for_reviewer: { tui: "an agent reviews it when one is free" },
    waits_for_merge: { tui: "approved. Work is merged one after the other" },
    paused: { tui: "nothing new starts until you press p" },
    cannot_start: { tui: "a problem or commands of the project need you first" },
    limit_reached: { tui: "it goes on by itself then. R tries it now" },
    done: { tui: "merged, or finished without changes" },
    cancelled: { tui: "you or the planner stopped it" },
    title: { tui: "States of a task" },
    symbols: { tui: "? ◆ ✗ need you, ● goes on by itself, ○ waits, ■ is on hold or paused" }
  },
  help_everywhere: {
    title: { tui: "Everywhere" },
    help: { tui: "show the keys that work where you are now. ? again shows this help, and esc closes either one" },
    board: { tui: "show all tasks as a board, or go back to the panes" },
    usage: { tui: "show what tokens were used for, or go back to the panes" },
    ideas: { tui: "discuss ideas, or go back to the panes" },
    find: { tui: "find a task by its number, words of its title or description, or a state such as running, next, on hold, paused, review, failed or merged. Below the tasks are all other texts with these words: the conversation, instructions, questions, reviews, summaries and the log. ↑ ↓ and the wheel move, enter or a click goes there, and esc closes it" },
    promote: { tui: "list the merged work that is not in your main branch yet. P again promotes it, after a question. Nothing is pushed. `choreographer promote` does the same in a shell" },
    agents_md: { tui: "while the top says that there is no AGENTS.md: A asks the planner to propose a task that writes one, and D never shows this again for the project" },
    links: { tui: "go to the next link that is visible in the pane with the focus: an address, a task such as #85, an image, or a button that copies code. enter opens it, and esc leaves" },
    images: { tui: "open the next image that is visible in the pane with the focus, in your default program. Agents open some while they work: the output, the conversation and the review show them, and a click opens one, too" },
    new_task: { tui: "add a task yourself, without the planner" },
    hold: { tui: "put the selected task on hold, or release it. If its work has begun, pause it, or let it go on. It asks for a reason, which you can leave empty. A pause of more than about an hour costs more tokens" },
    message_to_worker: { tui: "write to the worker of the selected task. A running worker stops what it is doing, reads the message and goes on. If its work waits, is paused or has failed, it reads the message when it goes on. The output and the review show all messages" },
    model: { tui: "choose the model for a task that has not started, if your settings offer several" },
    approach_first: { tui: "choose whether the worker of a task that has not started shows its approach first. The instructions of the task say what applies and why" },
    dissolve_group: { tui: "dissolve the group of the selected task. One worker does all tasks of a group together; without it, each starts on its own" },
    themes: { tui: "choose the colors of the screen. It shows each theme while you move through the list. enter or a click uses one until you quit, and esc goes back. With a, one light and one dark theme follow the background of the terminal. y copies the line that keeps the choice, for config.toml or choreographer.toml. Your own themes are in themes.toml, next to config.toml" },
    permissions: { tui: "see what connected agents, your own Claude Code or Codex sessions, may do in this project. choreographer.toml can only ask for a permission. It applies after you confirm it with enter and y, and until you revoke it with enter. It applies to every connected agent of the project. tab switches to what these agents have decided and why, where r marks one as read and a all of them" },
    pause: { tui: "pause or resume the project. While it is paused, running work is finished, nothing new starts, and the planner and the agents of ideas answer no new messages. A line at the top says so, and its button resumes, too" },
    leave: { tui: "leave: running work finishes in the background. It asks first if text is unsent" },
    try_now: { tui: "while a usage limit is reached and work waits for it: try now, because the limit can be lifted earlier. If it is still reached, the work waits again" },
    stop: { tui: "stop all work at once and leave. The work is kept, and goes on when you open the project again" },
    try_again: { tui: "while the screen says that the directory cannot be opened: try again, after you did in another terminal what it says. If the daemon was stopped, start it again" },
    allow_commands: { tui: "allow the commands of the project, after you have seen all of them. The button does the same, but asks once more" }
  },
  help_text_boxes: {
    title: { tui: "Text boxes" },
    send: { tui: "send" },
    new_line: { tui: "new line. shift+enter and alt+enter do the same, if the terminal reports them" },
    own_editor: { tui: "write the text in your own editor, from VISUAL or EDITOR in your shell. Save and close it, and the text is in the box. Only enter sends it" },
    leave: { tui: "leave the box and keep the text. A click on something else does the same" },
    label_unsent: { tui: "✎ unsent" },
    unsent: { tui: "the key that opened the box, or a click, continues the text" },
    empty: { tui: "clear the box, which also discards the draft" },
    undo: { tui: "undo and redo. ctrl+shift+z is redo, too" },
    move: { tui: "move. With alt or ctrl by word, and with shift they select" },
    line_ends: { tui: "start and end of the line. With ctrl, of the text" },
    remove_word: { tui: "remove a word" },
    label_drag_file: { tui: "drag a file" },
    drag_file: { tui: "add an image to a message, as PNG, JPEG, GIF or WebP, up to 10 MB each and 10 for a message" },
    paste_image: { tui: "add the image from the clipboard. Text is pasted with the key of the terminal" },
    label_image: { tui: "[image 1: … ✗]" },
    image: { tui: "an image of the message. A click removes it, and so does backspace at the start of the text, the last one first" },
    scroll: { tui: "scroll the text beside the box" },
    label_mouse: { tui: "mouse" },
    mouse: { tui: "click to set the cursor, drag to select" }
  },
  help_ideas: {
    title: { tui: "Ideas: discuss something before it becomes tasks" },
    plan_command: { tui: "at the start of a message to the planner, begins an idea with the rest of the text. It has an agent and a conversation of its own, and changes nothing in the plan" },
    write: { tui: "write to it. In a small window, enter first opens its conversation" },
    close: { tui: "close the idea without tasks, after a question, and open it again" },
    answer: { tui: "answer its open question with the same list as for the planner, go to the next question, or dismiss one without an answer" },
    hand_over: { tui: "let the architect decide the open question, or take it back. It works as for a proposal" },
    decide_rest: { tui: "let the agent decide the rest, after a question: it decides what is open and drafts the tasks. Nothing is in the plan yet" },
    label_decision: { tui: "✓ ... (you)" },
    decision: { tui: "a decision, and who made it: you or the agent. [ and ] scroll the questions, the decisions and the draft" },
    plan: { tui: "put the draft of the idea into the plan, after a question. In a draft, 1 is one of its own tasks and #12 one of the plan. (new), (changed) and (removed) say what is different since you wrote last" },
    stop_architect: { tui: "stop the architect while it is asked, after a question" },
    ask_architect: { tui: "begins a message to the architect, and the agent waits. It also works in the first message of a new idea" },
    tasks: { tui: "select one of the tasks that came from the idea, and open it" },
    switch: { tui: "in a small window, switch between the conversation and the questions, decisions and draft" },
    scroll: { tui: "scroll the conversation. G goes to its newest messages" },
    waiting: { tui: "at the bottom of the screen: the agent of an idea answered, asks something, has a draft for you or failed" },
    back: { tui: "go back. A text that you have not sent stays with its idea" }
  },
  help_board: {
    title: { tui: "Board: every task as a card in the column of its stage" },
    on_hold: { tui: "does not start until it is released with H. Below are the tasks that wait for it" },
    next: { tui: "all coming tasks in the order in which they will probably start, and what each one waits for. Work that was interrupted comes first" },
    label_order: { tui: "1st, 2nd" },
    order: { tui: "the place of a task in this order. The number after it is that of the task" },
    working: { tui: "agents work on it, review it or merge it" },
    needs_you: { tui: "a question, an approach, a review or a failure" },
    done: { tui: "the highest number is at the top" },
    move: { tui: "move between cards and columns. h j k l do the same" },
    open: { tui: "show the card in the panes, where you can decide about it" },
    label_drag_card: { tui: "drag a card" },
    drag_card: { tui: "in Next or On hold, change when its task starts. A line shows where it will be, and below the board is why it cannot go further. esc cancels" },
    move_card: { tui: "the same with the selected card, by one place" },
    graph: { tui: "close the board and show the graph" },
    panes: { tui: "close the board and go to that pane" }
  },
  help_used: {
    title: { tui: "What tokens and dollars were used for" },
    label_new_context: { tui: "new context" },
    new_context: { tui: "what the agents read for the first time. Together with the output, it decides about the bars and the order" },
    label_output: { tui: "output" },
    output: { tui: "what the agents wrote, including their thoughts" },
    label_cached: { tui: "cached" },
    cached: { tui: "what they read again. These are many more tokens, but each costs much less. c adds them to the charts" },
    label_steps: { tui: "steps" },
    steps: { tui: "how often the agent called its model. It reads everything again each time, so many steps mean many cached tokens. Codex does not report them" },
    at_least: { tui: "at least this, because some runs were cut off, go on or reported nothing" },
    move: { tui: "move in the list or in the map" },
    days: { tui: "today, the last 7 days, or everything" },
    dollars: { tui: "switch between tokens and dollars. These are list prices reported by Claude, and with a subscription not your bill. The cost of Codex is unknown" },
    milestones: { tui: "switch between tasks and milestones" },
    map: { tui: "switch between the list and the map, in which each task is as large as its share" },
    chart: { tui: "choose a column of the chart to see its exact numbers. In the list, ← → do the same. A click does, too" },
    open: { tui: "show the tasks of a milestone, the runs of a task or of the planner, and from there the task itself. A click does the same" },
    context: { tui: "in the runs of a task or of the planner: show what fills the context of the agent, and the largest files and results in it" },
    other_session: { tui: "in that view: the previous or the next session. A session can have several runs" },
    estimated: { tui: "estimated from the length of the text. The size of the whole context is measured, but Codex does not report it" },
    back: { tui: "go back step by step, and then close the view" },
    close: { tui: "close the view" }
  },
  help_panes: {
    title: { tui: "Panes" },
    focus: { tui: "focus the tasks, the details or the planner" },
    select: { tui: "select a task, or scroll the other panes" },
    label_finished: { tui: "▸ 12 finished" },
    finished: { tui: "the finished tasks of a milestone. A click shows and hides them" },
    open: { tui: "in the tasks, open the selected one. On a line of finished tasks, both keys show and hide them" },
    scroll: { tui: "scroll the details, or the conversation" },
    hide: { tui: "hide or show the tasks, or the conversation" },
    focus_mode: { tui: "switch the focus mode on or off: the pane with the focus keeps its colors, and the others are dimmed, the one under the mouse less. It needs 24-bit colors and lasts until you quit. `focus_mode = true` in config.toml turns it on at the start" },
    width: { tui: "make the pane with the focus wider or narrower. The middle takes from both sides. In the picture of the graph, they zoom" },
    normal_width: { tui: "back to the normal widths. Widths and hidden panes are kept for the next start" }
  },
  help_conversation: {
    title: { tui: "The conversation with the planner" },
    write: { tui: "write to the planner, like m" },
    message: { tui: "a message. Yours are on the right. The planner, the architect and connected agents are on the left. The name and the time are above the first of several in a row" },
    ask_architect: { tui: "begins a message that the architect answers instead of the planner, if config.toml or choreographer.toml has [roles.architect]. The planner stays quiet until you write to it, and then gets everything that you and the architect said" },
    label_sending: { tui: "○ Sending" },
    sending: { tui: "your message is on its way" },
    label_sent: { tui: "✓ Sent" },
    sent: { tui: "it is stored, and the planner reads it next" },
    label_read: { tui: "✓✓ Read" },
    read: { tui: "the planner works with it" },
    label_not_sent: { tui: "✗ Not sent" },
    not_sent: { tui: "it did not arrive. m, or a click, opens the text again" },
    events: { tui: "something happened: merged, failed, it needs you, cancelled, or something else. Click the number of a task to open it" },
    newest: { tui: "go to the first new message, or to the end. The button below the messages does the same, and is there while you read further up" },
    stop_architect: { tui: "while the architect is asked: stop it, after a question. Its answer is lost, and if the planner asked, it goes on without the advice. In an idea, it does the same" },
    start_fresh: { tui: "start fresh, after a question: the planner writes short notes and goes on with them, which costs less than a long session. Good before a long break. The conversation stays visible" }
  },
  help_details: {
    title: { tui: "Details: the selected task, in the middle" },
    next_view: { tui: "next view: output, changes so far, progress, approach, instructions, review, graph" },
    open_all: { tui: "in the output, open all long results and diffs, or close them" },
    graph: { tui: "graph of the open tasks, or back to the details" },
    finished: { tui: "in the graph, show the finished tasks, too, or hide them" },
    picture: { tui: "in the graph, switch between the picture and the text, if the terminal can show pictures" },
    fill_window: { tui: "in the graph, give it the whole window, or bring back the panes. esc does that, too" },
    zoom: { tui: "in the picture of the graph, zoom in, zoom out, or show everything again. The wheel zooms to the pointer, dragging moves the picture, and shift with the wheel moves it sideways" },
    select: { tui: "in the graph, select a task" },
    open: { tui: "answer the question, or review finished work. In the graph, show the task" },
    links: { tui: "move through the tasks under Needs, Waits for and Needed by. enter opens the selected one, and esc leaves the list" },
    way_back: { tui: "back to the task from which you opened this one, also over several steps" },
    label_images: { tui: "Images" },
    images: { tui: "what a task shows its worker and reviewers. While you see the instructions of a task, a dragged file or ctrl+v adds an image. A click opens one, and so do [ or ] and enter. Its ✗, or x after [ or ], removes it, after a question. Without a selected image, x rejects finished work" },
    cancel: { tui: "cancel the work as long as it is not finished" },
    reject: { tui: "reject finished work, from every view. With a selected image, remove that image" },
    label_long_title: { tui: "long title" },
    long_title: { tui: "in a low pane, the instructions start with the whole title" },
    back: { tui: "go back step by step, and then to the activity of the project" }
  },
  help_proposal: {
    title: { tui: "Proposal to change the plan" },
    decide: { tui: "accept or reject it" },
    hand_over: { tui: "let the architect decide, if there is one. It works at once, and also for a question. J again takes it back. If the architect leaves it to you, its advice is above the answers" },
    put_aside: { tui: "decide later. o shows it again" }
  },
  help_approach: {
    title: { tui: "Approach: what a worker will do, before it changes anything" },
    approve: { tui: "approve it, and the worker starts. If it has questions, you answer them first in a list, whose last step approves" },
    comment: { tui: "comment on it. The worker gets the comment with the answers that you have chosen so far, and writes a new version. You cannot approve while a comment is unsent" },
    scroll: { tui: "scroll it, also below the list of its questions" },
    cancel: { tui: "cancel the work" }
  },
  help_so_far: {
    title: { tui: "Changes so far: everything that unfinished work has changed" },
    move: { tui: "move by line or by file, like in a review. You can comment when it is finished" },
    new: { tui: "new since you last looked. It goes away when you leave the view and come back" }
  },
  help_review: {
    title: { tui: "Review of finished work" },
    width: { tui: "show the tasks and the conversation beside the review, or give it the whole width again. It has the whole width when you open it, and the panes come back when you leave it" },
    move: { tui: "move by line, when the details have the focus. page up/down moves faster" },
    files: { tui: "previous or next file, when the details have the focus" },
    files_everywhere: { tui: "the same, from every pane" },
    outline: { tui: "list the changed files, with the functions and types that were added (+), changed (~) or removed (-) in Rust, Ruby, Python, JavaScript and TypeScript. enter or a click jumps there, and esc goes back" },
    label_images: { tui: "Images" },
    images: { tui: "what the workers and reviewers of this work opened, such as screenshots, the newest first. e shows all of them, or only the first row again, and I opens one" },
    advised: { tui: "what a connected agent recommends, at the top of the review. It is no decision: you decide" },
    comment: { tui: "comment on the line" },
    request_changes: { tui: "send your comments and request changes, from every view" },
    approve: { tui: "approve and merge. This is not possible while there are comments" },
    reject: { tui: "reject the work, from every view. You can say why. Its branch is kept, comments are not sent, and the task is on hold until you release it with H" },
    leave: { tui: "leave, and discard your comments after a question. They are kept if you only go to something else" }
  },
  help_copy: {
    title: { tui: "Copy text" },
    label_button: { tui: "Copy" },
    button: { tui: "the button above a block of code copies all of it, exactly as it was written" },
    newest_code: { tui: "copy the newest code of the conversation. For other code, go to its button with L" },
    label_drag: { tui: "drag" },
    drag: { tui: "select text in the conversation, the details or a review. It is copied when you release the button. Go beyond the edge of the pane to scroll" },
    label_double_click: { tui: "double click" },
    double_click: { tui: "copy a word, a path or an option. A third click copies the whole line" },
    remove_selection: { tui: "remove the selection" },
    text_box: { tui: "copy what is selected in a text box. Without a selection, it leaves" },
    label_nothing_arrives: { tui: "nothing arrives" },
    nothing_arrives: { tui: "the terminal must allow programs to write to the clipboard, see docs/tui.md. Otherwise select with the terminal, see below" }
  },
  help_mouse: {
    title: { tui: "Mouse" },
    label_move: { tui: "move" },
    move: { tui: "what a click would press is a little brighter, and the pointer changes its shape if the terminal can do that" },
    label_click: { tui: "click" },
    click: { tui: "panes, tasks, cards, lines of a review, boxes of the graph, and every button. ▸ marks what is open" },
    label_click_again: { tui: "click again" },
    click_again: { tui: "open what is selected. In a review, wait a moment, because a double click selects a word" },
    label_click_lines: { tui: "click + 34 lines" },
    click_lines: { tui: "in the output, open this result. A click on its title or on show less closes it" },
    label_click_row: { tui: "click a row →" },
    click_row: { tui: "in the details, open a task that this one needs or that needs it. The button Back to leads back, until you select another task elsewhere" },
    label_click_link: { tui: "click a link" },
    click_link: { tui: "open it in the browser. If its text is not the address, you see the address first and are asked" },
    label_with_terminal: { tui: "with the terminal" },
    link_with_terminal: { tui: "its own key and click open a link, too. You may have to hold shift as well" },
    label_wheel: { tui: "wheel" },
    wheel: { tui: "scroll what is under the mouse, or move in a list, also while you write" },
    label_drag_bar: { tui: "drag ▐" },
    drag_bar: { tui: "scroll with the bar at the right edge. A click on the bar beside the handle moves it there. At the end, the conversation and the output follow new lines again" },
    long_line: { tui: "at the left edge of a review, a long line goes on there. The arrows, page up/down and the wheel show the rest. Shift and the wheel stay in this line" },
    label_drag: { tui: "drag" },
    drag: { tui: "move the graph. Shift and the wheel move it sideways" },
    label_drag_border: { tui: "drag ┃" },
    drag_border: { tui: "move the border between two panes. A double click brings back the normal width" },
    hide_pane: { tui: "in the title of a pane, hide it. At the edge of the screen, show it again" },
    select_with_terminal: { tui: "hold shift, or option or fn in some terminals, to select whole lines of the screen" }
  },
  questions: {
    stop_with_unsent: { tui: "Stop all work, leave, and discard your unsent text?" },
    yes_stop_all: { tui: "Yes, stop and leave" },
    no: { tui: "No" },
    stop: { tui: "Stop all work in this project and leave?" },
    leave: { tui: "Leave and discard your unsent text?" },
    yes_leave: { tui: "Yes, leave" },
    no_stay: { tui: "No, stay" },
    yes_cancel: "Yes, cancel it",
    no_keep: "No, keep it",
    dismiss: "Dismiss this question without an answer? The planner is told.",
    yes_dismiss: "Yes, dismiss it",
    leave_review: { tui: "Leave the review and discard your comments?" },
    yes_drop_comments: { tui: "Yes, discard them" },
    yes_accept: { tui: "Yes, accept" },
    yes_approve: { tui: "Yes, approve" },
    yes_start_fresh: "Yes, start fresh",
    no_go_on: "No, keep the session",
    yes_stop_architect: "Yes, stop it",
    no_wait: "No, wait for it",
    take_back: "Take this back? The architect also has something else to decide or to answer here, and that stops, too.",
    yes_take_back: "Yes, stop all of it",
    yes_open: { tui: "Yes, open it" },
    close_idea: "Close this idea without tasks? You can open it again.",
    yes_close_idea: "Yes, close it",
    no_keep_open: "No, keep it open",
    dismiss_in_idea: "Dismiss this question without an answer? The agent is told.",
    decide_rest: "Let the agent decide the rest? This ends the discussion: the agent withdraws its questions, decides what is open and drafts the tasks. Nothing is in the plan yet.",
    yes_decide_rest: "Yes, let it decide",
    yes_plan_idea: "Yes, put it into the plan",
    yes_remove: { tui: "Yes, remove it" },
    allow_command: { tui: "Allow this command of choreographer.toml?" },
    yes_allow: { tui: "Yes, allow" },
    yes_promote: { tui: "Yes, promote" },
    title: { tui: "Please answer first" }
  },
  deciding: {
    write_answer: { tui: "Write your answer in the box below." },
    write_answer_short: { tui: "Write your answer below." },
    write_changes: { tui: "Write in the box below what the worker has to change." },
    write_changes_short: { tui: "Write below what has to change." },
    write_approach_short: { tui: "Write below what has to be different." },
    write_pause: { tui: "Write in the box below why you pause this work. You can leave it empty." },
    write_pause_short: { tui: "Write below why you pause this." },
    write_work_rejection: { tui: "Write in the box below why you reject this work. You can leave it empty." },
    write_rejection_short: { tui: "Write below why you reject this." },
    write_rejection: { tui: "Write in the box below why you reject this. You can leave it empty." },
    accepted: { tui: "Accepted. The tasks start as soon as they can." },
    rejected: { tui: "Rejected. The plan stays as it is." },
    planner_answered: { tui: "Answered. The planner reads it." },
    answered_while_paused: { tui: "Answered. The work is paused, and goes on after you resume it with H." },
    approach_approved_while_paused: { tui: "Approved. The work is paused, and goes on after you resume it with H." },
    approach_commented_while_paused: { tui: "Sent. The work is paused, and goes on after you resume it with H." },
    answered: { tui: "Answered. The worker goes on." },
    approach_approved: { tui: "Approved. The worker starts the work when it is its turn." },
    approach_commented: { tui: "Sent. The worker writes a new version of its approach." },
    dismissed: { tui: "Dismissed. The planner is told." },
    approved_and_done: { tui: "Approved. It is done." },
    approved_but_misfit: { tui: "It does not fit the merged work any more. Its worker adapts it." },
    approved: { tui: "Approved. It is being merged." },
    changes_requested: { tui: "Sent. The worker makes the changes." },
    retried: { tui: "It is tried again when a worker is free." },
    cancelled: { tui: "Cancelled. Its branch is kept." },
    work_rejected: { tui: "Rejected. Its branch is kept." },
    work_rejected_1_task: { tui: "Rejected. The task is on hold until you release it with H." },
    work_rejected_many_tasks: { tui: "Rejected. Its tasks are on hold until you release each of them with H." },
    nothing_else: { tui: "Nothing else needs you now." },
    nothing_else_short: { tui: "Nothing else needs you." },
    project_needs_you: { tui: "The project still needs you. See the top of the screen." },
    project_needs_you_short: { tui: "See the top of the screen." },
    planner_question: { tui: "The planner waits for your answer. Read the question below, then answer it." },
    question_short: { tui: "Read the question, then answer it." },
    work_paused: { tui: "This work is paused. The worker goes on only after you resume it with H." },
    not_connected: { tui: "There is no connection to the daemon, so you cannot decide now.", web: "You can decide when the page is connected." },
    architect_decides: { tui: "You can wait for it, take it back, or decide yourself." },
    architect_decides_short: { tui: "You can still decide yourself." },
    proposal_short: { tui: "Read it, then accept or reject it." },
    misfit_short: { tui: "The reason is below." },
    only_reject: "It cannot be accepted, only rejected.",
    unsent_comment_short: { tui: "Send your comment." },
    unsent_comment: "You have an unsent comment. Send it, or clear the text box to approve.",
    failure_short: { tui: "Try again, or cancel this work." },
    changes_being_read: "The changes are still being loaded.",
    changes_not_seen: "Before you have seen them, you can only reject the work.",
    comments_short: { tui: "Send your comments." },
    has_comments: { tui: "You cannot approve while there are comments. Rejecting does not send them." },
    has_unsent_text: { tui: "You cannot approve while you have unsent text. Rejecting does not send it." },
    review_short: { tui: "Approve, ask for changes, or reject." },
    stopped_work: { web: "The project is stopped. Start it to decide about this work." },
    work_gone: { web: "This work is not in the open project any more." }
  },
  notifications: {
    proposal: { tui: "New plan" },
    question: { tui: "Question" },
    approach: { tui: "Approach" },
    planner_question: { tui: "Planner asks" },
    idea_question: { tui: "Question about an idea" },
    idea_draft: { tui: "Draft" },
    review: { tui: "Review" },
    failure: { tui: "Failed" },
    commands: { tui: "Allow commands: choreographer.toml wants to run some" }
  },
  task_links: {
    on_hold: { tui: "Waits for what is on hold" },
    together: { tui: "Done together with", web: "Done together by one worker" },
    needs: "Needs",
    waits_for: { tui: "Waits for" },
    needed_by: "Needed by"
  },
  theme_list: {
    replace_in_project: { tui: "replace the theme in choreographer.toml, which applies before config.toml:" },
    replace_global: { tui: "replace the theme in config.toml for all projects, or add a line to choreographer.toml for this one, above the first [table]:" },
    add: { tui: "add a line to config.toml for all projects, or to choreographer.toml for this one, above the first [table]:" },
    copied_replace_in_project: { tui: "Copied. Replace the theme in choreographer.toml with it" },
    copied_replace_global: { tui: "Copied. Replace the one in config.toml, or put it on top of choreographer.toml" },
    copied_add: { tui: "Copied. Add it to config.toml or choreographer.toml, above the first [table]" }
  },
  places: {
    inbox: { web: "Inbox" },
    plan: { web: "Plan" },
    chat: { web: "Chat" },
    files: { web: "Files" },
    label: { web: "Places" }
  },
  connection: {
    no_answer_try_again: { web: "The server did not answer. Try again." },
    no_answer_text_kept: { web: "The server did not answer. What you wrote is still here. Try again." },
    no_answer: { web: "The server did not answer." },
    unexpected_answer: { web: "The server gave an unexpected answer." },
    cannot_send: { web: "You can send it when the page is connected." },
    connecting_old: { web: "Connecting... This may be old." },
    connecting: { web: "Connecting..." },
    connected: { web: "Connected" },
    other_version: { web: "The daemon has another version. End `choreographer web` and start it again." },
    no_daemon: { web: "The daemon is not running. It starts when you open Choreographer on your computer." },
    unexpected_daemon_answer: { web: "The daemon gave an unexpected answer." }
  },
  architect: {
    thinking: "The architect is thinking",
    waiting: "Waiting for the architect",
    stop_label: { web: "Stop the architect" },
    stopping: { web: "Stopping..." },
    decides_button: { web: "The architect decides" },
    decides: "The architect decides this",
    read_decision_button: { web: "Read what was decided" }
  },
  attaching: {
    add_button: { web: "Add images" },
    photos_button: { web: "Photos" },
    camera_button: { web: "Camera" },
    images: { web: "Images of this message" }
  },
  code_blocks: {
    copy_button: { web: "Copy code" },
    copied: { web: "Copied" },
    not_copied: { web: "Could not copy. Select the text instead." }
  },
  failed: {
    title: { web: "Failed" },
    not_here: { web: "Loading the failed work..." },
    no_reason: { web: "The reason is not known." },
    not_failed: { web: "This work is no longer marked as failed." }
  },
  views: {
    label: { web: "Views" },
    graph: { web: "Graph" },
    list: { web: "List" }
  },
  start_fresh: {
    stopped: { web: "The project is stopped. Start it to let the planner start fresh." },
    no_answer: { web: "The server did not answer. Check the conversation before you try again." },
    title: { web: "Start fresh" },
    paused: { web: "The project is paused. Resume it to let the planner start fresh." },
    starts: { web: "The planner starts fresh now." },
    impossible: { web: "The planner cannot start fresh now." }
  },
  projects: {
    unknown: { web: "Project" },
    title: { web: "Projects" },
    empty: { web: "No projects yet." },
    how_to_open: { web: "Open one with Choreographer on your computer." },
    not_open: { web: "This project is not open any more." },
    not_known: { web: "Choreographer does not know this project." }
  },
  inbox: {
    what_it_shows: { web: "What the Inbox shows" },
    all_projects_button: { web: "All projects" },
    empty: { web: "Nothing needs you." },
    empty_in_all: { web: "Nothing waits in your open projects." },
    not_open_here: { web: "No project is open on this device." },
    none_open: { web: "No project is open." },
    choose_project: { web: "Choose one to see what needs you." },
    show_projects_button: { web: "Show the projects" },
    decide_in_tui: { web: "Cards without › can only be decided in the TUI." }
  },
  limits: {
    stopped: { web: "The project is stopped. Start it to see the limits." },
    not_here: { web: "Loading the limits..." },
    unknown: { web: "No limits are known: only Claude reports them, with a subscription and while agents work." }
  },
  notification_settings: {
    title: { web: "Notifications" },
    test_button: { web: "Send a test in 10 seconds" },
    about_test: { web: "Lock your phone after you tap." },
    turning_on: { web: "Turning on..." },
    turning_off: { web: "Turning off..." },
    asking_server: { web: "Checking whether notifications are on..." },
    ended: { web: "The subscription has ended. Turn it on again." },
    test_waits: { web: "The test is sent in a few seconds. Lock your phone now." },
    test_accepted: { web: "The push service accepted the test. If nothing arrives, look at the notification settings of your phone and browser." },
    is_on: { web: "On for this device. Only projects that you opened since `choreographer web` was started send any." },
    is_off: { web: "Get a notification on this device when something needs you. Only projects that you opened since `choreographer web` was started send any." },
    no_push_service: { web: 'Your browser could not reach its push service. In Brave, turn on "Use Google services for push messaging" under Settings, Privacy and security. Then close Brave completely and open it again.' },
    not_ready: { web: "The page is not ready for this yet. Close it, open it again, and try once more." },
    blocked: { web: "Notifications are blocked for this page. Allow them in the site settings of your browser, then turn this on again." },
    not_allowed: { web: "Notifications were not allowed. Turn them on again and choose Allow." },
    at_localhost: { web: "Not available at localhost. Open the page through Tailscale." },
    not_installed: { web: "Add this page to your home screen first, and open it from there." },
    unsupported: { web: "This browser cannot receive notifications." },
    unknown_service: { web: "Choreographer does not know the push service of this browser." },
    test_title: { web: "Notifications work" },
    test_text: { web: "This is a test from Choreographer." },
    not_wanted: { web: "Notifications are off for this device." },
    unreached: { web: "Your computer could not reach the push service." }
  },
  pairing: {
    wrong_code: { web: "This code is wrong or not valid any more. Press enter in the terminal for a new one." },
    not_reached: { web: "The server cannot be reached." },
    connect_button: { web: "Connect this device" }
  },
  images: {
    not_kept: { web: "This image is no longer available." },
    not_in_conversation: { web: "This image is not in the conversation any more." },
    not_in_message: { web: "This image is not in your message any more." },
    previous_button: { web: "Previous image" },
    next_button: { web: "Next image" },
    download_button: { web: "Download" },
    loading: { web: "Loading the image" },
    not_on_computer: { web: "An image is not on your computer any more. Send the message again." }
  },
  run_button: {
    pause: { web: "Pause" },
    pausing: { web: "Pausing..." },
    resume: { web: "Resume" },
    resuming: { web: "Resuming..." },
    start: { web: "Start" },
    starting: { web: "Starting..." },
    no_answer: { web: "The server did not answer. Check the state before you try again." }
  },
  unreached: {
    title: { web: "Your computer cannot be reached" },
    check: { web: "Check this:" },
    tailscale: { web: "Tailscale is connected on this phone." },
    computer: { web: "Your computer is awake and online." },
    tries_again: { web: "This page tries again by itself." },
    trying: { web: "Trying..." }
  }
};

// src/worker.ts
var WORKER = "/worker.js";
var isCopy = document.querySelector('script[src$="?copy"]') !== null;
var isLocal = /^(localhost|.*\.localhost|127\..*|\[::1\])$/.test(location.hostname);
function startWorker() {
  if (location.protocol !== "https:" || isLocal || !("serviceWorker" in navigator)) return;
  const { trustedTypes } = window;
  const policy = trustedTypes?.createPolicy("worker", {
    createScriptURL(address) {
      if (address !== WORKER) throw new TypeError("This is not the address of the worker.");
      return address;
    }
  });
  navigator.serviceWorker.register(policy?.createScriptURL(WORKER) ?? WORKER).then((registration) => registration.update()).catch((error) => console.warn("The page cannot be kept for later:", error));
}

// src/kept.ts
var KEPT = "kept";
var before = take();
var left = /* @__PURE__ */ new Map();
var keepers = /* @__PURE__ */ new Map();
function take() {
  const text15 = isCopy ? null : sessionStorage.getItem(KEPT);
  if (text15 === null) return /* @__PURE__ */ new Map();
  sessionStorage.removeItem(KEPT);
  return new Map(Object.entries(JSON.parse(text15)));
}
function keepAll() {
  try {
    const now2 = Object.fromEntries([...left, ...[...keepers].map(([name8, keeper]) => [name8, keeper()])]);
    sessionStorage.setItem(KEPT, JSON.stringify(now2));
    return true;
  } catch {
    return false;
  }
}
function takeOne(name8) {
  const value = left.get(name8) ?? before.get(name8);
  left.delete(name8);
  before.delete(name8);
  return value;
}
function useKeeper(name8, now2, isLasting) {
  const newest3 = _2(now2);
  newest3.current = now2;
  d2(() => {
    const keeper = () => newest3.current();
    keepers.set(name8, keeper);
    return () => {
      if (isLasting) left.set(name8, keeper());
      if (keepers.get(name8) === keeper) keepers.delete(name8);
    };
  }, [name8]);
}
function useKeptState(name8, first5, isLasting = false) {
  const state9 = s2(() => takeOne(name8) ?? first5());
  useKeeper(name8, () => state9[0], isLasting);
  return state9;
}
var foldsIn = (element) => [...element.querySelectorAll("details")];
function nameOf(fold2) {
  const line9 = fold2.querySelector("summary");
  return line9?.dataset.stop ?? line9?.textContent ?? "";
}
function useKeptScroll(ref, name8, isWanted = () => true, isLasting = false) {
  useKeeper(name8, () => {
    const element = ref.current;
    if (!element || !isWanted()) return void 0;
    const open9 = foldsIn(element).filter((fold2) => fold2.open).map(nameOf);
    return { top: element.scrollTop, open: open9 };
  }, isLasting);
  d2(() => {
    const scrolled = takeOne(name8);
    if (scrolled && ref.current) return restore(ref.current, scrolled);
  }, [name8]);
}
function restore(element, { top: top5, open: open9 }) {
  const closed2 = [...open9];
  let opening = 0;
  let isOver2 = false;
  const update = () => {
    for (const fold2 of foldsIn(element)) {
      const index = fold2.open ? -1 : closed2.indexOf(nameOf(fold2));
      if (index < 0) continue;
      closed2.splice(index, 1);
      opening += 1;
      fold2.addEventListener("toggle", () => {
        opening -= 1;
        if (!isOver2) update();
      }, { once: true });
      fold2.open = true;
    }
    element.scrollTop = top5;
    if (closed2.length === 0 && opening === 0 && Math.abs(element.scrollTop - top5) < 2) stop5();
  };
  const watcher = new MutationObserver(update);
  const events = ["pointerdown", "wheel", "keydown"];
  const stop5 = () => {
    isOver2 = true;
    watcher.disconnect();
    for (const event of events) removeEventListener(event, stop5, true);
  };
  watcher.observe(element, { childList: true, subtree: true });
  for (const event of events) addEventListener(event, stop5, true);
  update();
  return stop5;
}

// src/latest.ts
var HEADER = "Page-Version";
var TRIED = "tried versions";
var SETTLED = 300;
var QUIET = 200;
var TEXT_FIELDS = "textarea, input:not([type=radio], [type=checkbox])";
var own = document.querySelector('meta[name="version"]')?.content;
var wanted;
var isLoading = false;
var timer;
var holds = 0;
var left2 = null;
function readTried() {
  return JSON.parse(sessionStorage.getItem(TRIED) ?? "[]");
}
function forgetTried(version2) {
  sessionStorage.setItem(TRIED, JSON.stringify(readTried().filter((one) => one !== version2)));
}
if (isCopy) sessionStorage.removeItem(TRIED);
else if (own && readTried().includes(own)) forgetTried(own);
function compareVersion({ headers }) {
  const version2 = headers.get(HEADER);
  if (!version2 || !own) return;
  wanted = version2 === own ? void 0 : version2;
  loadSoon();
}
function hold() {
  holds += 1;
  stopLoading();
  let isOver2 = false;
  return () => {
    if (isOver2) return;
    isOver2 = true;
    holds -= 1;
    loadSoon();
  };
}
function isWriting() {
  const field3 = document.activeElement;
  return !!field3?.matches(TEXT_FIELDS) && field3 !== left2 && field3.value !== "";
}
function loadSoon() {
  if (!wanted) return;
  clearTimeout(timer);
  timer = setTimeout(load, SETTLED);
}
function load() {
  if (!wanted || isLoading || holds > 0 || isWriting()) return;
  const tried = readTried();
  if (tried.includes(wanted) || !keepAll()) return;
  try {
    sessionStorage.setItem(TRIED, JSON.stringify([...tried, wanted]));
  } catch {
    return;
  }
  isLoading = true;
  location.reload();
}
function stopLoading() {
  if (!isLoading) return;
  isLoading = false;
  window.stop();
  if (wanted) forgetTried(wanted);
}
function watchUser() {
  const passive = { capture: true, passive: true };
  let finger;
  addEventListener("touchstart", ({ target }) => {
    finger ??= hold();
    const over = ({ touches }) => {
      target?.removeEventListener("touchend", over);
      target?.removeEventListener("touchcancel", over);
      if (touches?.length) return;
      finger?.();
      finger = void 0;
    };
    target?.addEventListener("touchend", over);
    target?.addEventListener("touchcancel", over);
  }, passive);
  let scrolling;
  let resting;
  addEventListener("scroll", () => {
    scrolling ??= hold();
    clearTimeout(resting);
    resting = setTimeout(() => {
      scrolling?.();
      scrolling = void 0;
    }, QUIET);
  }, passive);
  addEventListener("input", () => {
    left2 = null;
    stopLoading();
    loadSoon();
  }, passive);
  addEventListener("pointerdown", ({ target }) => {
    if (target === left2) left2 = null;
  }, passive);
  addEventListener("focusout", loadSoon, passive);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") left2 = document.activeElement;
    loadSoon();
  });
}

// src/api.ts
var SECRET = "secret";
var NotPaired = class extends Error {
};
function isPaired() {
  return localStorage.getItem(SECRET) !== null;
}
async function pair(code5) {
  const body2 = { code: code5 };
  const release4 = hold();
  try {
    const response = await fetch("/api/pair", { method: "POST", body: JSON.stringify(body2) });
    compareVersion(response);
    if (response.status === 401) return false;
    if (!response.ok) throw new Error(`the server answered ${response.status}`);
    const paired = await response.json();
    localStorage.setItem(SECRET, paired.secret);
    return true;
  } finally {
    release4();
  }
}
var PATIENCE = 1e4;
async function send(message3, waiting3 = {}) {
  const { patience = PATIENCE, signal } = waiting3;
  const ending = new AbortController();
  const end3 = () => ending.abort();
  signal?.addEventListener("abort", end3);
  let timer4;
  const wait = () => {
    clearTimeout(timer4);
    timer4 = setTimeout(end3, patience);
  };
  try {
    wait();
    const init = { body: JSON.stringify(message3), signal: ending.signal };
    const response = await request("/api/send", init);
    const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
    let text15 = "";
    for (; ; ) {
      wait();
      const { done: done2, value } = await reader.read();
      if (done2) return JSON.parse(text15);
      text15 += value;
    }
  } finally {
    clearTimeout(timer4);
    signal?.removeEventListener("abort", end3);
  }
}
var IMAGE_PATIENCE = 3e4;
var SLOWEST = 25;
async function sendImage(project2, name8, image5) {
  const signal = AbortSignal.timeout(IMAGE_PATIENCE + image5.size / SLOWEST);
  const encoded = encodeURIComponent([...name8].slice(0, 100).join(""));
  const headers = { "Image-Project": `${project2}`, "Image-Name": encoded };
  const response = await request("/api/images/add", { body: image5, headers, signal });
  return response.json();
}
var Gone = class extends Error {
};
function readImage(wanted2) {
  return readBytes("/api/images/read", wanted2);
}
function readFileImage(project2, path3) {
  const wanted2 = { project: project2, path: path3 };
  return readBytes("/api/files/image", wanted2);
}
async function readBytes(address, wanted2) {
  const signal = AbortSignal.timeout(2 * IMAGE_PATIENCE);
  const response = await request(address, { body: JSON.stringify(wanted2), signal });
  return response.blob();
}
async function request(path3, init) {
  const secret = localStorage.getItem(SECRET);
  if (secret === null) throw new NotPaired();
  const headers = { ...init.headers, Authorization: `Bearer ${secret}` };
  const response = await fetch(path3, { ...init, method: "POST", headers });
  compareVersion(response);
  if (response.status === 401) {
    if (localStorage.getItem(SECRET) === secret) localStorage.removeItem(SECRET);
    throw new NotPaired();
  }
  if (response.status === 410) throw new Gone();
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  return response;
}
function ask(message3, onAnswer) {
  const leaving4 = new AbortController();
  const { signal } = leaving4;
  void send(message3, { signal }).catch(() => void 0).then((answer3) => !signal.aborted && onAnswer(answer3));
  return () => leaving4.abort();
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

// src/icons.tsx
var draw = (path3, isFilled = false) => () => /* @__PURE__ */ a3(
  "svg",
  {
    viewBox: "0 0 24 24",
    width: "18",
    height: "18",
    fill: isFilled ? "currentColor" : "none",
    stroke: "currentColor",
    "stroke-width": "2.2",
    "stroke-linecap": "round",
    "stroke-linejoin": "round",
    "aria-hidden": "true",
    children: /* @__PURE__ */ a3("path", { d: path3 })
  }
);
var InboxIcon = draw("M4 13.5L6.5 5h11L20 13.5V19H4zM4 13.5h4.5l1.5 2.5h4l1.5-2.5H20");
var ProjectsIcon = draw("M4 4h5v5H4zM15 4h5v5h-5zM4 15h5v5H4zM15 15h5v5h-5z");
var PauseIcon = draw("M8.5 5.5v13M15.5 5.5v13");
var CommentIcon = draw("M4.5 5h15v10.5H12l-4.5 4v-4h-3z");
var AgentIcon = draw("M9 4v5M15 4v5M6.5 9h11v2.5a5.5 5.5 0 0 1-11 0zM12 17v3.5");
var GoOnIcon = draw("M8 5.5l10 6.5-10 6.5z", true);
var SendIcon = draw("M12 19V5.5M6 11.5l6-6 6 6");
var DownloadIcon = draw("M12 4.5v10.5M6.5 9.5L12 15l5.5-5.5M5.5 19.5h13");
var ImageIcon = draw("M3.5 4.5h17v15h-17zM4.5 17l5-5 6.5 6.5M15.5 9.5h.01");
var CameraIcon = draw("M4 8h3.5L9 5.5h6L16.5 8H20v11H4zM12 10.5a2.7 2.7 0 1 0 0 5.4a2.7 2.7 0 1 0 0-5.4");
var TickIcon = draw("M5 12.5l4.5 4.5L19 7.5");
var ListIcon = draw("M4.5 6h.01M10 6h10M4.5 12h.01M10 12h10M4.5 18h.01M10 18h10");
var GraphIcon = draw("M4 9.5h5v5H4zM15 4h5v5h-5zM15 15h5v5h-5zM9 12h2.5M15 6.5h-1.5q-2 0-2 2v7q0 2 2 2H15");
var RowsIcon = draw("M5 5v14M5 5h.01M5 12h.01M5 19h.01M10.5 5H20M10.5 12H20M10.5 19H20");
var BoardIcon = draw("M4.5 5v14M12 5v7M19.5 5v10");
var AllIcon = draw("M4.5 9V4.5H9M15 4.5h4.5V9M19.5 15v4.5H15M9 19.5H4.5V15");
var CrossIcon = draw("M6.5 6.5l11 11M17.5 6.5l-11 11");
var CopyIcon = draw("M5.5 8.5h10v10h-10zM8.5 8.5V5.5h10v10h-3");
var TreeIcon = draw("M4.5 6H20M9 12h11M9 18h11M4.5 6v12M4.5 12h1M4.5 18h1");
var ColumnsIcon = draw("M3.5 5h17v14h-17zM9.2 5v14M14.8 5v14");
var SearchIcon = draw("M10.5 4.5a6 6 0 1 0 0 12a6 6 0 1 0 0-12M15 15l4.5 4.5");
var FolderIcon = draw("M3.5 5.5h6l2 3h9v10.5h-17z");
var FileIcon = draw("M6.5 4.5H13l4.5 4.5v10.5h-11z");
var LinkIcon = draw("M7 17L17 7M8.5 7H17v8.5");
var SubmoduleIcon = draw("M4.5 4.5h15v15h-15zM10 10h4v4h-4z");
var ChooseIcon = draw("M6 9.5l6 6 6-6");
var BackIcon = draw("M14.5 5.5L8 12l6.5 6.5");
var NextIcon = draw("M9.5 5.5L16 12l-6.5 6.5");
var MinusIcon = draw("M6 12h12");
var PlusIcon = draw("M12 5.5v13M5.5 12h13");
var FreshIcon = draw("M12 20v-7.5M12 12.5c0-4.5-2.5-7-7.5-7c0 4.5 2.5 7 7.5 7zM12 15.5c0-3.5 2.5-5.5 7-5.5c0 3.5-2.5 5.5-7 5.5z");
var PencilIcon = draw("M5 19l1-4.5L15.5 5l3.5 3.5L9.5 18z");
var SIGNS = {
  // A wrench.
  working: ["working", draw("M15.5 4a4.7 4.7 0 1 0 4.5 4.5M12 12l-6.5 6.5")],
  // A magnifier.
  agent_reviews: ["working", draw("M10.5 5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0-11M15 15l4.5 4.5")],
  // Two lines that become one.
  merging: ["working", draw("M6 4.5c0 5 6 4.5 6 9.5v6M18 4.5c0 5-6 4.5-6 9.5")],
  on_hold: ["hold", PauseIcon],
  comes_after: ["rest", draw("M6 5v5a4 4 0 0 0 4 4h8M14 9.5l4.5 4.5-4.5 4.5")],
  // An hourglass.
  waits_for_turn: ["rest", draw("M7 5h10L7 19h10z")],
  // Lines of a text whose end is missing.
  needs_instructions: ["rest", draw("M5.5 7h13M5.5 12h13M5.5 17h5")],
  done: ["good", TickIcon],
  cancelled: ["rest", MinusIcon],
  answer: ["you", draw("M8 8.5a4 4 0 1 1 6.2 3.3c-1.5 1-2.2 1.5-2.2 2.7M12 19.5h.01")],
  // A signpost.
  approach: ["you", draw("M5 5h10.5l4 4-4 4H5zM11 13v6.5")],
  // An eye.
  review: ["you", draw("M3 12c3-4.5 6-6.5 9-6.5s6 2 9 6.5c-3 4.5-6 6.5-9 6.5s-6-2-9-6.5zM12 12h.01")],
  failed: ["bad", CrossIcon],
  // A folded map.
  plan: ["you", draw("M3.5 6.5l5.5-2 6 2.5 5.5-2v12.5l-5.5 2-6-2.5-5.5 2zM9 5v12M15 7v12")],
  planner: ["you", CommentIcon],
  // A light bulb.
  idea: ["you", draw("M9.5 15.5c-2-1.2-3.2-3-3.2-5.2a5.7 5.7 0 0 1 11.4 0c0 2.2-1.2 4-3.2 5.2zM10.5 20h3")],
  // A sheet of paper.
  draft: ["you", draw("M6.5 4.5H13l4.5 4.5v10.5h-11zM10.5 14.5h3")],
  warning: ["you", draw("M12 5v8M12 18.5h.01")],
  added: ["good", PlusIcon],
  changed: ["working", PencilIcon],
  removed: ["bad", MinusIcon],
  fresh: ["you", FreshIcon],
  decisions: ["rest", AgentIcon],
  projects: ["rest", ProjectsIcon],
  // A gauge with its needle.
  usage: ["rest", draw("M5.6 18a8.5 8.5 0 1 1 12.8 0M12 13l3.5-4")]
};

// ../../choreographer-texts/texts.json with { type: 'json' }
var texts_default2 = {
  windows: {
    unsent_text: { tui: "unsent text" }
  },
  status: {
    needs_you: { tui: "NEEDS YOU" },
    now: "NOW",
    read_before_allowing: { tui: "You can allow the commands when you have read them all." },
    connecting: { tui: "connecting to the daemon..." },
    daemon_stopped: { tui: "the daemon was stopped" },
    allow_commands: { tui: "! Allow commands, see below", web: "Allow commands" },
    mistake_in_settings: { tui: "! Mistake in the settings, see below", web: "Mistake in the settings" },
    problem: { tui: "! Problem, see below", web: "Problem" },
    nothing_needed: { tui: "Nothing right now." },
    no_daemon: { tui: "Unknown without the daemon." },
    allow_button: { tui: "allow these commands" },
    read_on_button: { tui: "read more" },
    find_button: { tui: "find" },
    try_now_button: { tui: "try now" },
    allow_in_tui: { web: "This project has commands that you have not allowed. You can allow them in the TUI." }
  },
  paused: {
    stopping: { tui: "Everything is being stopped, and the work is kept." },
    stopped: { tui: "Everything was stopped, and the work is kept." },
    stopped_short: { tui: "The work is kept." },
    planner_finishes: { tui: "Nothing new starts, and the planner answers no new messages." },
    planner_and_architect_wait: { tui: "Nothing new starts, and the planner and the architect do not answer." },
    planner_waits: { tui: "Nothing new starts, and the planner does not answer." },
    planner_waits_short: { tui: "Nothing starts, the planner does not answer." },
    nothing_starts: { tui: "Nothing new starts." },
    resume_button: { tui: "resume" },
    answered_later: { tui: "Answered later." }
  },
  idle: {
    nothing_runs: "Nothing runs.",
    needs_you: { tui: "Nothing runs: everything waits for you." },
    other_projects: { tui: "Nothing runs: other projects use all workers." },
    limit: { tui: "Nothing runs: a usage limit is reached. Press R to try now." },
    starts_soon: { tui: "Nothing runs yet. The next work waits for a free worker." },
    merges_next: { tui: "Nothing runs yet. Approved work is merged next." },
    needs_decision: { tui: "Nothing runs: everything waits for you. Press o." },
    no_instructions: { tui: "Nothing runs: no task has instructions yet. Press m and ask the planner." },
    on_hold: { tui: "Nothing runs: all open tasks are on hold. Select one and press H to release it." },
    paused: { tui: "Nothing runs: all open work is paused. Select one and press H to resume it." },
    paused_or_on_hold: { tui: "Nothing runs: all open work is paused or on hold. Select one and press H." },
    ask_planner: { tui: "Nothing runs. Press m and ask the planner how to go on." },
    no_work: { tui: "Nothing runs: there is no work yet. Press m and say what you want." },
    all_done: { tui: "Nothing runs: all tasks are done. Press m to plan more." }
  },
  instructions: {
    missing: { tui: "No AGENTS.md: agents have to explore the code for each task." },
    missing_short: { tui: "No AGENTS.md: agents explore the code each time." },
    missing_shortest: { tui: "No AGENTS.md" },
    ask_button: { tui: "ask the planner" },
    hide_button: { tui: "do not show again" }
  },
  opening: {
    title: { tui: "This directory cannot be opened" },
    run_commands: { tui: "Run the commands in another terminal, in this directory. Then try again here." },
    try_again: { tui: "try again" },
    trying: { tui: "Trying again..." }
  },
  plan: {
    empty: { tui: "There are no tasks yet. Press m and tell the planner what you want.", web: "There are no tasks yet." },
    empty_with_proposal: { tui: "The planner proposes tasks. Press o to read the proposal and to decide." },
    without_milestone: "Without a milestone",
    tasks: "Tasks",
    other_work: "Other work",
    stopped: { web: "The project is stopped. Start it to see its tasks." },
    proposed: { web: "Proposed" }
  },
  task: {
    no_reason: { tui: "No reason given." },
    how_to_release: { tui: "It starts only after it is released with H." },
    on_hold: { tui: "On hold" },
    how_to_resume: { tui: "The worker goes on only after you resume it with H." },
    paused: { tui: "Paused" },
    starts: { tui: "Starts" },
    description: "Description",
    images_reach_worker: { tui: "The worker sees changes here in its next turn." },
    images: "Images",
    likely_changes: { tui: "Files likely to change" },
    instructions: "Instructions",
    no_instructions: { tui: "The planner writes them shortly before the task starts." },
    agent_review: { tui: "An agent reviews the work." },
    same_code: { tui: "Both change the same code." },
    image: { web: "Image" }
  },
  models: {
    default: { tui: "default" },
    about_default: { tui: "The setting for workers" },
    title: { tui: "Which model works on this task?" }
  },
  proposal: {
    only_removed: "Nothing new. Something was removed or moved.",
    stopped: { web: "The project is stopped. Start it to decide about its plan." },
    title: { web: "New plan" },
    not_here: { web: "Loading the new plan..." },
    plan_changed: { web: "This proposal has changed. The new version is above. Read it before you accept." },
    added: { web: "Added" },
    changed: { web: "Changed" },
    removed: { web: "Removed" },
    no_changes: { web: "No changes to show" }
  },
  graph: {
    drag_hint: { tui: " drag to move " },
    only_task_finished: { tui: "The only task is finished. Press d to show it." },
    hide_finished_button: { tui: "Hide finished" },
    as_text_button: { tui: "Show as text" },
    as_picture_button: { tui: "Show as picture" },
    show_panes_button: { tui: "Show panes" },
    fill_window_button: { tui: "Fill window" },
    zoom_in_button: "Zoom in",
    zoom_out_button: "Zoom out",
    show_all_button: "Show all",
    all_finished: { web: "All tasks are finished." },
    not_connected: { web: "The graph appears when the page is connected." },
    reading: { web: "Loading the graph..." },
    as_rows_button: { web: "Show as rows" },
    as_boxes_button: { web: "Show as boxes" },
    details_button: { web: "Details ›" }
  },
  board: {
    closed_column: { tui: "Click to open" },
    not_in_plan: "Not in the plan",
    close_hint: { tui: "close board" },
    change_order_hint: { tui: "change order" },
    reading: { web: "Loading the board..." },
    not_connected: { web: "The board appears when the page is connected." },
    columns: { web: "Columns" }
  },
  details: {
    select_task: { tui: "Select a task in the list to see its details." },
    reading_changes: { tui: "Loading the changes... If this takes long, press enter to try again.", web: "Loading the changes..." },
    activity: { tui: "Activity of the project" },
    decision_of_worker: "Decision of the worker",
    suggestions: "Suggestions for the documentation",
    stopped: { web: "The project is stopped. Start it to see the progress of this task." },
    task_changed: { web: "This task was changed while you were reading. You see its newest text." },
    title: { web: "Task" },
    not_here: { web: "Loading the task..." },
    overview_tab: { web: "Overview" },
    why_it_failed: { web: "Why it failed" },
    summary: { web: "Summary" },
    task_title: { web: "Title" },
    work_tab: { web: "Work" },
    reading: { web: "Loading the details..." },
    label: { web: "Details of the task" },
    look_at_approach_button: { web: "Look at the approach" },
    review_button: { web: "Review" },
    try_again_or_cancel_button: { web: "Try again or cancel" },
    decide_in_tui: { web: "You can only decide this in the TUI." },
    model: { web: "Model" },
    task_gone: { web: "This task is not in the plan of the open project any more." }
  },
  output: {
    see_instructions: { tui: "Press v until you see the instructions." },
    empty_queued: { tui: "There is no output yet, because no worker has started." },
    empty_finished: "There is no output.",
    empty: "There is no output yet. It appears here as soon as the agent does something.",
    show_button: { tui: "show" },
    show_less_button: { tui: "show less" },
    finding: { tui: "Finding" },
    progress: { tui: "Progress" },
    steps: "Steps",
    maybe_others: "Another command may have changed these files",
    unfinished_call: { tui: "Not finished, because the run ended first" },
    images: "Images",
    not_allowed: { web: "Not allowed" },
    used_on: { web: "Used on" },
    text: { web: "Output" },
    end_of_text: { web: "End of the output" },
    newest: { web: "Newest output" },
    last: { web: "Last output" },
    to_newest_button: { web: "↓ Newest" },
    reading: { web: "Loading the output..." },
    not_connected: { web: "The output cannot be loaded now." },
    trying_again: { web: "The output could not be loaded. Trying again..." },
    reading_earlier: { web: "Loading earlier entries..." },
    show_earlier_button: { web: "Show earlier entries" },
    entry_gone: { web: "This entry is no longer available." },
    reading_entry: { web: "Loading..." },
    entry_not_connected: { web: "This cannot be loaded now." },
    fold_button: { web: "− Show less" },
    unfold_button: { web: "+ Show all of it" },
    new_file: { web: "New file" },
    deleted_file: { web: "Deleted" },
    changed_file: { web: "Changed" }
  },
  progress: {
    notes: { tui: "Notes, newest first" }
  },
  so_far: {
    new: { tui: "new since you last looked" },
    paused: { tui: "The work is paused. It goes on only after you press H." },
    prepares_approach: { tui: "The worker prepares its approach and changes nothing yet." },
    works: { tui: "The worker is still working on it." },
    approach_waits: { tui: "The worker waits for your decision about its approach." },
    question_waits: { tui: "The worker waits for an answer." },
    in_review: { tui: "The worker is done, and an agent reviews it." },
    failed: { tui: "The work has failed and does not go on by itself." },
    waits_for_turn: { tui: "The worker goes on when it is its turn." },
    reading: { tui: "Loading the changes..." },
    empty: { tui: "No changes yet." }
  },
  approach: {
    comment_of_agent: { tui: "Its comment" },
    answers_of_agent: { tui: "Its answers" },
    your_comment: { tui: "Your comment" },
    your_answers: { tui: "Your answers" },
    comment: { tui: "Comment" },
    answers: { tui: "Answers" },
    approved: { tui: "This approach was approved." },
    question: { tui: "Its question" },
    questions: { tui: "Its questions" },
    stopped: { web: "The project is stopped. Start it to decide about this approach." },
    title: { web: "Approach" },
    not_here: { web: "Loading the approach..." },
    answers_are_sent: { web: "The answers that you have chosen are sent, too." },
    what_has_to_differ: { web: "What has to be different? The worker then hands in a new version." }
  },
  question_pane: {
    planner_first: { tui: "The planner looks at this first, but you can answer too." },
    left_to_you: "The architect leaves this to you",
    stopped: { web: "The project is stopped. Start it to answer its questions." },
    title: { web: "Question" },
    not_here: { web: "Loading the question..." }
  },
  recommendations: {
    why: "Why",
    you_decide: "Nothing is decided yet. You decide."
  },
  answering: {
    unfinished_comment: { tui: "You have not finished your comment." },
    unfinished_answer: { tui: "You have not finished your answer." },
    check_title: { tui: "Your answers" },
    check_and_approve: { tui: "Check them, then approve with them." },
    check_and_send: { tui: "Check them, then send them together." },
    check_tab: { tui: "Check" },
    can_choose_several: "You can choose several.",
    own_answer: "Write my own answer",
    not_answered: { tui: "Not answered yet" },
    close_button: { tui: "Close" },
    check_button: { tui: "Check your answers" },
    approve_with_answers_button: { tui: "Approve with these answers" },
    send_all_button: { tui: "Send all answers" },
    go_to_missing_button: { tui: "Go to the missing answer" },
    write_button: { tui: "Write" },
    approve_with_answer_button: { tui: "Approve with this answer" },
    send_button: "Send",
    next_button: { tui: "Next" },
    switch_button: { tui: "Select or unselect" },
    comment_button: { tui: "Comment" },
    edit_comment_button: { tui: "Edit comment" },
    back_button: { tui: "Back" },
    leave_button: { tui: "Leave" },
    own_answer_label: { web: "My own answer" },
    optional_comment: { web: "Comment (optional)" },
    write_answer: { web: "Write an answer." }
  },
  review: {
    top: { tui: "Summary and checks" },
    files_button: { tui: "files" },
    more_in_output: { tui: "The Output view shows all of it." },
    title: { web: "Review" },
    not_here: { web: "Loading the review..." },
    add_comment_button: { web: "Add" },
    change_comment_button: { web: "Change" },
    read_new_version_button: { web: "Read the new version" },
    comments_on_last_version: { web: "Comments on the previous version" },
    comments_are_sent: { web: "They are sent with the others." },
    comments_not_shown: { web: "Their lines are not shown here. They are sent with the others." },
    changes: { web: "Changes" },
    tasks: { web: "Tasks" },
    messages_to_worker: { web: "Messages that the worker has read" },
    checks: { web: "Checks" },
    fewer_images_button: { web: "Show fewer" },
    all_changes: { web: "All changes" },
    new_changes: { web: "New since your review" },
    which_changes: { web: "Which changes to show" },
    reading_new_changes: { web: "Loading the new changes..." },
    no_new_changes: { web: "Nothing has changed since your review." },
    your_comment: { web: "Your comment:" },
    older_comment: { web: "You wrote this for an earlier version. Read it again." },
    approve_all: { web: "You approve all changes, also those that are not shown here." },
    unsent_comment: { web: "You have an unsent comment. Send it, or remove it to approve." },
    work_changed: { web: "The work has changed since you read it. Nothing was sent." },
    line_gone: { web: "A comment is on a line that does not exist. Nothing was sent." }
  },
  files: {
    title: { tui: "Files" },
    more_lines: { web: "More lines follow..." },
    how_to_show: { web: "How to show this file" },
    formatted_button: { web: "Formatted" },
    picture_button: { web: "Picture" },
    source_button: { web: "Source" },
    show_all_button: { web: "Show all files" },
    empty_file: { web: "This file is empty." },
    too_large: { web: "This file is too large to show." },
    binary: { web: "This file is neither text nor an image." },
    missing: { web: "This file is not on the branch choreographer/integration, or not any more." },
    back_button: { web: "Back to all files" },
    only_merged: { web: "Only merged work, without the changes under review." },
    no_branch: { web: "The files appear here after the first merged work." },
    ask_planner_button: { web: "Ask the planner" },
    stopped: { web: "This project is stopped. Start it to see its files." },
    tree_button: { web: "Tree" },
    columns_button: { web: "Columns" },
    find_button: { web: "Find files" },
    clear_button: { web: "Clear" },
    found: { web: "Found files" },
    nothing_found: { web: "No files found." }
  },
  ready: {
    promote_button: { tui: "Promote" },
    nothing_left: { tui: "The main branch has all merged work." },
    no_daemon: { tui: "There is no connection to the daemon, so you cannot promote now." },
    promoting: { tui: "Promoting..." },
    title: { tui: "Ready for main" },
    open_hint: { tui: "open the task" }
  },
  find: {
    title: { tui: "Find" },
    about_empty: { tui: "Last opened tasks, then running and next ones. Type a number or words" },
    about_states: { tui: "You can also type a state: running, next, on hold, paused, review, failed, merged" },
    empty: { tui: "Nothing runs or comes next. Type to find other tasks and texts" },
    searching: { tui: "No tasks found. Searching all other texts..." },
    nothing_found: { tui: "Nothing found. Try fewer letters" }
  },
  themes: {
    few_colors: { tui: "Themes need 24-bit colors. This terminal shows fewer, so all of them look the same here." },
    unknown_background: { tui: "The terminal does not tell its background, so the dark theme is used." },
    title: { tui: "Themes" },
    follow_button: { tui: "Follow light and dark" },
    use_hint: { tui: "use" },
    copy_hint: { tui: "copy" }
  },
  decisions: {
    mark_all_as_read: "Mark all as read",
    mark_all_as_read_hint: { tui: "mark all as read" },
    tab: "Decisions",
    window: { tui: "Connected agents", web: "Decisions of connected agents" },
    reading: "Loading the decisions...",
    loading_older: "Loading older ones...",
    empty: "Connected agents have decided nothing yet. If you allow them to answer questions, to approve approaches or to review finished work, you see here what they decided and why.",
    back_to_list_hint: { tui: "back to the list" },
    mark_as_read_hint: { tui: "mark as read" },
    unnamed_agent: { tui: "Connected agent" },
    of_planner: "Question from the planner",
    approved_work: "Approved the finished work",
    asked_for_changes: "Requested changes to the finished work",
    go_to_task: { tui: "Go to task" },
    go_to_idea: { tui: "Go to idea" },
    go_to_question: { tui: "Go to question" },
    mark_as_read: "Mark as read",
    decision: { tui: "Decision" },
    comment: "Comment",
    changes: "Changes",
    question: "Question",
    answer: "Answer",
    questions: "Questions",
    answers: "Answers",
    reason: "Reason",
    tab_hint: { tui: "decisions" },
    stopped: { web: "The project is stopped. Start it to see the decisions." },
    new: { web: "● New" },
    show_older_button: { web: "Show older ones" }
  },
  permissions: {
    tab: { tui: "Permissions" },
    asked_short: { tui: "Agents ask for permissions." },
    how_to_request: { tui: "To request it, put this under [mcp] in choreographer.toml:" },
    is_requested: { tui: "It applies only after you confirm it." },
    is_confirmed: { tui: "It applies until you revoke it, or the file no longer asks." },
    about: { tui: "What your own Claude Code or Codex sessions may do in this project. A permission applies to every connected agent, because their names cannot be verified." },
    mistake: { tui: "choreographer.toml has a mistake, so no permission applies now. Those that you confirmed apply again as soon as the file is correct." },
    look_button: { tui: "show" },
    confirm_button: { tui: "Confirm" },
    revoke_button: { tui: "Revoke" },
    answer_worker_questions: { tui: "Answer what a worker asks, once the question was passed on to you. The questions of an approach are not included." },
    answer_planner_questions: { tui: "Answer what the planner asks you." },
    answer_idea_questions: { tui: "Answer what comes up while you discuss an idea." },
    approve_approaches: { tui: "Approve an approach or ask for changes, and answer its questions." },
    message_workers: { tui: "Write to a worker. Its messages are advice and decide nothing." },
    message_ideas: { tui: "Write to the agent of an idea, also about its draft. This is advice and decides nothing." },
    retry_and_cancel_work: { tui: "Try failed work again, which costs tokens, and cancel work, which also removes the instructions of its task." },
    recommend_work_decisions: { tui: "Tell you whether it would approve finished work or ask for changes. You decide." },
    request_work_changes: { tui: "Ask the worker for changes to finished work, which costs tokens. After a few times in a row, only you can send it back." },
    approve_work: { tui: "Approve work in your place, which is then merged. All checks must have passed, and work that [review] reserves for you stays with you. If you loosen those rules or change checks, you confirm this again." },
    confirm_hint: { tui: "confirm" },
    revoke_hint: { tui: "revoke" },
    yes_button: { tui: "Yes, confirm" },
    no_button: { tui: "No" }
  },
  usage: {
    by_kind: "By kind",
    context_column: { tui: "Largest context" },
    loading: { tui: "Loading the numbers…" },
    empty: "No agent has run yet. After the first run, you see here what tokens were used for.",
    empty_period: "No agent ran in this time.",
    tokens_hint: { tui: "tokens" },
    dollars_hint: { tui: "dollars" },
    other_session_hint: { tui: "other session" },
    context_hint: { tui: "what fills the context" },
    exact_numbers_hint: { tui: "exact numbers" },
    milestones_hint: { tui: "milestones" },
    tasks_hint: { tui: "tasks" },
    map_hint: { tui: "map" },
    list_hint: { tui: "list" },
    title: "Usage",
    today_tab: "Today",
    week_tab: "7 days",
    all_tab: "All",
    tokens_button: "Tokens",
    dollars_button: "Dollars",
    cached_included_button: { tui: "Cached included" },
    include_cached_button: { tui: "Include cached" },
    tasks_tab: "Tasks",
    milestones_tab: "Milestones",
    list_tab: { tui: "List" },
    map_tab: { tui: "Map" },
    over_time_with_cached: { tui: "Over time, with cached" },
    over_time: "Over time",
    no_room_for_map: { tui: "Make the terminal larger to see the map." },
    for_work: { tui: "Work" },
    for_review: { tui: "Review" },
    for_check: { tui: "Check" },
    for_merge: { tui: "Merge" },
    for_planning: { tui: "Planning" },
    for_handover: { tui: "Handover" },
    for_architect: { tui: "Architect" },
    context_button: { tui: "What fills the context" },
    empty_runs: { tui: "Nothing in this time." },
    cost_column: { tui: "Cost" },
    new_column: { tui: "New" },
    output_column: { tui: "Output" },
    cached_column: { tui: "Cached" },
    purpose_column: { tui: "For" },
    model_column: { tui: "Model" },
    started_column: { tui: "Started" },
    time_column: { tui: "Time" },
    steps_column: { tui: "Steps" },
    context_column_short: { tui: "Context" },
    older_numbers: { web: "The newest numbers could not be loaded, so these are older." },
    not_read: { web: "The numbers could not be loaded." },
    period: { web: "Period" },
    unit: { web: "Unit" },
    about_graphs: { web: "The graphs show new context and output, without cached tokens." },
    most: { web: "Highest usage" },
    rows: { web: "Rows" },
    no_column: { web: "No column is chosen" },
    choose_column: { web: "Tap a column for its exact numbers." }
  },
  context: {
    about_not_visible: { tui: "Not visible: thoughts, and later messages to the agent" },
    empty: { tui: "No agent has worked on this yet." },
    reading: { tui: "Loading what the agent did…" },
    estimated: { tui: "~ estimated from the length of the text" },
    later_button: { tui: "Later" },
    earlier_button: { tui: "Earlier" },
    size_unknown: { tui: "The agent did not report the size. These are only the parts that are visible." },
    compacted_once: { tui: "Compacted once. This shows the context since then" },
    incomplete: { tui: "Some of the output is missing, so parts can be missing or too small" },
    instructions: { tui: "Instructions" },
    summary: { tui: "Summary" },
    files: { tui: "Files read" },
    commands: { tui: "Output of commands" },
    tools: { tui: "Other tools" },
    own_text: { tui: "Agent's own text" },
    not_visible: { tui: "Not visible" },
    largest_items: { tui: "Largest items" }
  },
  ideas: {
    empty_new: "What do you have in mind? Describe your idea and we will come up with a proposal.",
    unsent_answer: { tui: "Your answer is not sent" },
    answering: { tui: "Your answer" },
    answer_button: "Answer",
    dismiss_button: { tui: "Dismiss" },
    more_in_answer: { tui: "… Press Answer to see it all" },
    decide_rest_hint: { tui: "let the agent decide" },
    next_question_hint: { tui: "next" },
    next_task_hint: { tui: "next task" },
    questions_tab: { tui: "Questions" },
    decisions_tab: { tui: "Decisions" },
    draft_tab: { tui: "Draft" },
    in_plan_tab: { tui: "In the plan" },
    conversation_tab: { tui: "Conversation" },
    back_button: { tui: "Back" },
    title: "Ideas",
    new_button: "New idea",
    planned_and_closed: "PLANNED AND CLOSED",
    close_idea_hint: { tui: "close idea" },
    open_again_hint: { tui: "open again" },
    new_title: "New idea",
    list_button: { tui: "Ideas" },
    write_hint: { tui: "write" },
    accept_hint: { tui: "put into the plan" },
    empty: { tui: "There are no messages." },
    loading: { tui: "Loading the conversation…" },
    is_planned: "Its tasks are in the plan.",
    is_closed: "This idea is closed.",
    open_again_button: "Open again",
    ask_for_new_draft: "Ask the agent for a new draft.",
    accept_button: "Put into the plan",
    parts: { web: "Parts of the idea" },
    stopped_deciding: { web: "The project is stopped. Start it to decide about its ideas." },
    not_in_project: { web: "This idea is not in the project." },
    no_answer: { web: "The server did not answer. Check the idea before you try again." },
    decide_rest_button: { web: "Let the agent decide" },
    sheet_title: { web: "Decisions and draft" },
    unnamed: { web: "Idea" },
    not_here: { web: "Loading the idea..." },
    close_button: { web: "Close this idea" },
    no_decisions: { web: "Nothing is decided yet." },
    stopped: { web: "This project is stopped. Start it to see its ideas." },
    open_ideas: { web: "IDEAS" },
    no_ideas: { web: "Discuss an idea with an agent before there are any tasks. Nothing changes in the plan." },
    unsent: { web: "✎ Not sent" },
    back_to_inbox_button: { web: "Back to the Inbox" },
    back_to_ideas_button: { web: "Back to all ideas" },
    maybe_arrived: { web: "It is not clear whether this was sent. If it was, the idea is in the list." }
  },
  conversation: {
    to_end_button: { tui: "To the end" },
    empty: { tui: "There is no conversation yet. Press m and tell the planner what you want to build.", web: "Tell the planner what you want to build or change, and it plans the tasks for it." },
    today: "Today",
    yesterday: "Yesterday",
    you: "You",
    planner: "Planner",
    connected_agent: "Connected agent",
    architect: "Architect",
    to_architect: "You ask the architect",
    agent_of_idea: "Agent",
    write_again_button: "Write again",
    stop_button: "Stop",
    after_failure: "Write a message to try again.",
    answer_button: "Answer",
    recommended: { web: "★ Recommended" },
    unfinished: { web: "○ Not finished" },
    maybe_arrived: { web: "It is not clear whether this was sent. If it was, it is shown here as sent." },
    closed_before_sending: { web: "The page was closed before this was sent." },
    stopped: { web: "This project is stopped. Start it to talk to the planner." },
    to_new_button: { web: "↓ New messages" },
    thinking: "Thinking",
    answered_by_agent: { web: "Answered by a connected agent" }
  },
  buttons: {
    board: "Board",
    usage: "Usage",
    focus_mode: { tui: "Focus" },
    go_to_comment: { tui: "go to it" },
    reject: "Reject",
    open_to_decide: { tui: "Open it to decide" },
    answer: "Answer",
    dismiss: "Dismiss",
    accept: "Accept",
    cancel_work: "Cancel this work",
    comment: "Comment",
    approve: "Approve",
    try_again: "Try again",
    read_changes_again: { tui: "Read them again" },
    look_at_changes: { tui: "Look at the changes" },
    request_changes: "Request changes",
    approve_anyway: "Approve anyway",
    changes_so_far: { tui: "Changes so far" },
    hand_over: "Let the architect decide",
    take_back: "Take it back",
    back: { web: "Back" },
    sending: { web: "Sending..." },
    send: { web: "Send" },
    remove: { web: "Remove" },
    read_again: { web: "Read it again" },
    close: { web: "Close" }
  },
  key_hints: {
    scroll: { tui: "scroll" },
    continue: { tui: "continue" },
    own_editor_short: { tui: "edit" },
    own_editor: { tui: "editor" },
    help: { tui: "help" },
    add: { tui: "add" },
    approve: { tui: "approve" },
    put_on_hold: { tui: "put on hold" },
    pause: { tui: "pause" },
    reject: { tui: "reject" },
    send: { tui: "send" },
    leave: { tui: "leave" },
    new_line: { tui: "new line" },
    empty: { tui: "clear" },
    add_image: { tui: "add image" },
    start_daemon: { tui: "start the daemon" },
    decide: { tui: "decide" },
    continue_message: { tui: "continue message" },
    message: { tui: "write to planner" },
    board: { tui: "board" },
    usage: { tui: "usage" },
    ideas: { tui: "ideas" },
    ideas_1_waits: { tui: "ideas: 1 waits" },
    ideas_2_wait: { tui: "ideas: 2 wait" },
    ideas_3_wait: { tui: "ideas: 3 wait" },
    ideas_many_wait: { tui: "ideas: 4+ wait" },
    continue_new_task: { tui: "continue new task" },
    new_task: { tui: "new task" },
    resume: { tui: "resume" },
    stop: { tui: "stop" },
    permissions: { tui: "permissions" },
    new_decisions: { tui: "new decisions" },
    next_pane: { tui: "next pane" },
    end_focus_mode: { tui: "end focus mode" },
    focus_mode: { tui: "focus mode" },
    next_link: { tui: "next link" },
    leave_links: { tui: "leave the links" },
    hide_finished: { tui: "hide finished" },
    show_finished: { tui: "show finished" },
    details: { tui: "details" },
    start_fresh: { tui: "start fresh" },
    more: { tui: "more" },
    try_now: { tui: "try now" },
    open_image: { tui: "open image" },
    move: { tui: "move" },
    choose: { tui: "choose" },
    keep: { tui: "keep" },
    open_task: { tui: "open task" },
    more_or_fewer: { tui: "show more/fewer" },
    remove_image: { tui: "remove image" },
    show_as_text: { tui: "show as text" },
    show_as_picture: { tui: "show as picture" },
    show_panes: { tui: "show panes" },
    fill_window: { tui: "fill window" },
    zoom: { tui: "zoom" },
    show_all: { tui: "show all" },
    model: { tui: "model" },
    no_approach_first: { tui: "skip approach" },
    approach_first: { tui: "approach first" },
    close_all: { tui: "close all output" },
    open_all: { tui: "open all output" },
    fewer_images: { tui: "fewer images" },
    all_images: { tui: "all images" },
    to_linked_task: { tui: "linked items" },
    next_view: { tui: "next view" },
    message_to_worker: { tui: "write to worker" },
    release: { tui: "release" },
    hold: { tui: "hold" },
    dissolve_group: { tui: "dissolve group" },
    put_aside: { tui: "decide later" },
    other_file: { tui: "prev/next file" },
    comment: { tui: "comment" },
    back: { tui: "back" },
    leave_list: { tui: "leave the list" },
    answer: { tui: "answer" },
    cancel: { tui: "cancel" },
    review: { tui: "review" },
    close: { tui: "close" },
    close_help: { tui: "close the help" },
    themes: { tui: "themes" },
    all_keys: { tui: "All keys" },
    close_list: { tui: "Close" },
    copy_code: { tui: "copy code" },
    open_link: { tui: "open link" },
    whole_width: { tui: "whole width" },
    go_to_it: { tui: "go to it" },
    open: { tui: "open" },
    show: { tui: "show" },
    show_fewer: { tui: "show fewer" }
  },
  text_boxes: {
    invite_idea_or_architect: "Describe your idea or ask @architect",
    invite_idea: "Describe your idea",
    invite_about_idea_or_architect: "Write about this idea or to @architect",
    invite_about_idea: "Write about this idea",
    invite_planner_or_architect: "Write to planner or @architect",
    invite_planner: "Write to the planner",
    title_for_architect: "Ask the architect",
    title_rejection: { tui: "Why do you reject this? The planner reads it", web: "Why do you reject this? The planner reads it. You can leave it empty." },
    title_new_task: { tui: "New task: title" },
    title_unsent: { tui: "Unsent message" },
    unsent_choice: { tui: "You have chosen something, but not sent it" },
    worker_paused: { tui: "It reads this when the work is resumed." },
    worker_failed: { tui: "It reads this when you try the work again." },
    worker_running: { tui: "It stops what it is doing now, reads this and goes on." },
    worker_later: { tui: "It reads this when its next turn begins." },
    too_long: { web: "This is too long to send at once. Send it in parts." },
    preparing_images: { web: "Preparing the images." },
    send_button: { web: "Send (Ctrl+Enter)" }
  },
  notices: {
    answer_first: { tui: "Please answer the question first. Any other key or click means no." },
    release_to_move: { tui: "Release to put it there. esc cancels." },
    release_for_nothing: { tui: "If you release it here, nothing changes." },
    stopping: { tui: "Stopping..." },
    keys_go_to_search: { tui: "All keys go to the search. Closing it changes nothing." },
    keys_go_to_list: { tui: "All keys go to the list. Closing it changes nothing." },
    keys_go_to_themes: { tui: "All keys go to the list. Closing it brings back your colors." },
    keys_go_to_text_box: { tui: "All keys go to the text box. It keeps your text when you leave it." },
    keys_go_to_help: { tui: "Close this list first, then use its keys." },
    work_decided: { tui: "This work does not wait for a review any more" },
    work_misfit: { tui: "This work does not fit the merged work any more and goes back to its worker" },
    pane_widest: { tui: "This pane cannot be made wider" },
    pane_narrowest: { tui: "This pane cannot be made narrower" },
    terminal_too_small: { tui: "Make the terminal larger to read this first" },
    project_commands: { tui: "choreographer.toml wants to run these commands:" },
    no_group: { tui: "Select a task that is in a group and has not started, to dissolve the group" },
    no_line_to_comment: { tui: "Move to a line of a file to comment on it" },
    send_or_drop_comments: { tui: "Press r to send your comments, or press esc to discard them" },
    unsent_about_work: { tui: "You have unsent text about this work. Send it, or clear the text box" },
    newer_work: { tui: "There is a newer version of this work" },
    task_gone: { tui: "This task is not in the plan any more" },
    task_started: { tui: "This task has started, so it cannot be put on hold any more" },
    task_on_hold: { tui: "This task is on hold already" },
    proposal_decided: { tui: "This proposal does not wait for you any more", web: "This proposal does not wait for you any more." },
    no_code: { tui: "There is no code in the conversation" },
    no_tasks: { tui: "There are no tasks yet" },
    changes_without_text: { tui: "Say what has to change" },
    changes_being_read: { tui: "The changes are still being loaded. Try again in a moment" },
    not_connected: { tui: "Not connected to the daemon" },
    comments_moved: { tui: "Your comments moved to this new version. Read them again." },
    no_editor: { tui: "No editor is set. Set EDITOR in your shell, such as export EDITOR=vim, and start choreographer again." },
    newer_approach: { tui: "There is a newer version of this approach", web: "There is a newer version of this approach." },
    approach_decided: { tui: "This approach does not wait for a decision any more", web: "This approach does not wait for a decision any more." },
    approach_unsent_comment: { tui: "You have an unsent comment on this approach. Send it, or clear the text box" },
    approach_without_text: { tui: "Say what has to be different" },
    no_task_for_approach: { tui: "Select a task that has not started, to choose whether its worker shows its approach first" },
    architect_ended: "The architect has ended already, so nothing was stopped",
    question_over: { tui: "This question does not wait for an answer any more", web: "This question does not wait for an answer any more." },
    question_new: { tui: "This has just appeared. Read it, then press enter again" },
    nothing_chosen: { tui: "Choose an answer, or write your own", web: "Choose an answer, or write your own." },
    idea_planned: { tui: "The tasks of this idea are in the plan already" },
    idea_closed_reopen: { tui: "This idea is closed. Press r to open it again" },
    idea_without_draft: { tui: "This idea has no draft yet" },
    draft_changed: { tui: "The draft has changed. Read it again before you put it into the plan", web: "The draft has changed. Read it again before you put it into the plan." },
    draft_misfit: { tui: "The draft does not fit the plan any more" },
    idea_not_open: { tui: "This idea is not open any more" },
    no_task_to_move: { tui: "Select a task that has not started, to move it" },
    chosen_task_gone: { tui: "The chosen task is not in the plan any more" },
    focus_mode_colors: { tui: "The focus mode needs a terminal with 24-bit colors" },
    idea_closed: { tui: "This idea is closed now" },
    idea_closed_write: { tui: "Press r to open this idea again, then write to it" },
    idea_without_question: { tui: "This idea has no open question" },
    idea_closed_text_kept: { tui: "This idea is closed now. Your text is kept" },
    image_for_done_task: { tui: "This task is done, so nobody would see the image" },
    no_work_at_limit: { tui: "No work waits for a limit" },
    link_gone: { tui: "This link is not visible any more" },
    no_image: { tui: "No image is visible in this pane" },
    no_link: { tui: "No link is visible in this pane" },
    no_other_models: { tui: "Your settings offer no other models" },
    no_task_for_model: { tui: "Select a task that has not started, to choose its model" },
    model_fixed: { tui: "The model of this task cannot be changed any more" },
    no_task_to_pause: { tui: "Select a task to put it on hold, or to pause its work" },
    work_paused: { tui: "This work is paused already" },
    work_not_pausable: { tui: "This work cannot be paused any more" },
    search_left_out: { tui: "Later messages are not shown here. Use the search to find them." },
    nothing_to_promote: { tui: "No merged work waits for the main branch" },
    work_finished: { tui: "This work is finished. Press x to reject it" },
    idea_gone: { tui: "This idea does not exist any more" },
    work_now_in_review: { tui: "The work was finished just now, and this is its review. Press the key again" },
    task_without_worker: { tui: "This task has not started, so it has no worker yet. Write to the planner instead" },
    no_worker_selected: { tui: "Select a task that has a worker, to write to it" }
  },
  help: {
    step_1: { tui: "Press m and tell the planner what you want to build." },
    step_2: { tui: "The planner proposes tasks. Press o to read the proposal and to decide." },
    step_3: { tui: "Workers do the tasks by themselves, each in its own copy of the project." },
    step_4: { tui: "Press o when something needs you: a question, an approach, a draft, or work to review." },
    step_5: { tui: "Press P to see what is merged, and to bring it into your main branch." },
    title: { tui: "Help" },
    steps_title: { tui: "How it works" },
    start_title: { tui: "How to start" }
  },
  help_top: {
    title: { tui: "The top of the screen" },
    label_needs_you: { tui: "NEEDS YOU" },
    needs_you: { tui: "every decision that waits for you. Click one, or press o for the first" },
    label_now: { tui: "NOW" },
    now: { tui: "what every agent does at this moment. Click one to see its task" },
    label_step: { tui: "3/6 Write tests" },
    step: { tui: "a worker is at step 3 of 6. It lists the steps itself, and they take different times" },
    label_free_worker: { tui: "1 worker free" },
    free_worker: { tui: "why no other work starts, although tasks are left" },
    label_promote: { tui: "Promote 5 tasks" },
    promote: { tui: "merged work that your main branch does not have yet. Click it, or press P" },
    label_no_agents_md: { tui: "No AGENTS.md" },
    no_agents_md: { tui: "agents have no description of the project. The planner can propose a task that writes one" },
    label_more: { tui: "+2 more" },
    more: { tui: "click to see the others. The list of tasks has them, too" }
  },
  help_deciding: {
    title: { tui: "What needs you: the colored place at the top of the details" },
    label_open_item: { tui: "▸◆ Review: ..." },
    open_item: { tui: "the open item of NEEDS YOU. The details start with the same title and color. Below it is what to do, and a button for each answer" },
    label_green: { tui: "green" },
    green: { tui: "the most likely answer. A dark red one discards something" },
    accept: { tui: "accept a proposal, answer a question, approve an approach, or approve and merge" },
    request_changes: { tui: "request changes with all your comments, comment on an approach, or try failed work again" },
    reject: { tui: "reject a proposal, or finished work, whose task is then on hold until you release it with H. Or dismiss a question of the planner without an answer" },
    cancel: { tui: "cancel work that asks, shows its approach or has failed. In a review, c comments on the line" },
    confirm: { tui: "answer a question that replaces the buttons, or that is in the middle of the screen. esc and all other keys mean no" },
    next: { tui: "after a decision, go to the next one. The message goes away when you do something else" }
  },
  help_answers: {
    title: { tui: "The list of answers to a question" },
    move: { tui: "move to an answer, or choose it by its number. A click chooses, too. Nothing is sent before you press enter" },
    switch: { tui: "switch an answer on or off, if you can choose several" },
    send: { tui: "send your answer. With several questions, go to the next one, and send all of them at the end" },
    other_question: { tui: "go back to an earlier question, or on to the next one" },
    scroll: { tui: "scroll a long question" },
    recommended: { tui: "what the worker or the planner recommends, and why" },
    advised: { tui: "what a connected agent recommends, and why. It is no answer: you decide" }
  },
  keys_now: {
    comment_on_answer: { tui: "add a comment to your answer" },
    leave_answers: { tui: "leave the list. What you have chosen stays" },
    decide: { tui: "go to what needs a decision" },
    message: { tui: "write to the planner" },
    choose_idea: { tui: "choose an idea" },
    new_idea: { tui: "begin a new idea" },
    close_board: { tui: "close the board" },
    files: { tui: "list the changed files, to jump to one" },
    answer_yourself: { tui: "answer the question yourself" },
    comment_on_line: { tui: "comment on the line of a file" },
    cancel: { tui: "cancel the work, after a question" },
    other_file: { tui: "go to the previous or next file" },
    review: { tui: "show the changes that wait for your review" },
    show_task: { tui: "show the selected task" },
    open_task: { tui: "open the task" },
    more_or_fewer: { tui: "show more or fewer of these tasks" },
    open_image: { tui: "open the image" },
    remove_image: { tui: "remove the image from the task, after a question" },
    leave_list: { tui: "leave the list of linked tasks and images" },
    put_aside: { tui: "decide later. It still waits, and o shows it again" },
    back: { tui: "go back" },
    close: { tui: "go back to the activity of the project" },
    hold: { tui: "put the task on hold, so that it does not start" },
    release: { tui: "release the task, so that it can start" },
    pause: { tui: "pause the work on the task" },
    resume: { tui: "resume the paused work on the task" },
    message_to_worker: { tui: "write to the worker" },
    dissolve_group: { tui: "dissolve the group of the task" },
    model: { tui: "choose the model for the task" },
    approach_first: { tui: "let the worker show its approach first" },
    no_approach_first: { tui: "let the worker start without showing its approach" },
    hide_finished_in_graph: { tui: "hide the finished tasks in the graph" },
    show_finished_in_graph: { tui: "show the finished tasks in the graph, too" },
    show_panes_by_graph: { tui: "show the tasks and the conversation beside the graph" },
    fill_window: { tui: "give the graph the whole window" },
    zoom: { tui: "zoom in or out" },
    show_all: { tui: "show the whole graph again" },
    next_image: { tui: "open the next image that is visible" },
    all_images: { tui: "show all images" },
    fewer_images: { tui: "show only the first row of images" },
    open_all: { tui: "open all long results and diffs" },
    close_all: { tui: "close all long results and diffs" },
    to_linked_task: { tui: "go through the linked tasks and images" },
    next_view: { tui: "show the next view" },
    show_card: { tui: "show the card in the panes, where you can decide" },
    move_on_board: { tui: "move between the cards and columns" },
    move_card: { tui: "change when the card starts, by one place" },
    open_used: { tui: "show what is behind the selected row" },
    close_usage: { tui: "close the usage" },
    exact_numbers: { tui: "choose a column of the chart to see its numbers" },
    other_session: { tui: "show the previous or the next session" },
    by_milestones: { tui: "show milestones instead of tasks" },
    by_tasks: { tui: "show tasks instead of milestones" },
    as_map: { tui: "show a map instead of the list" },
    as_list: { tui: "show the list instead of the map" },
    in_dollars: { tui: "show dollars instead of tokens" },
    in_tokens: { tui: "show tokens instead of dollars" },
    fills_context: { tui: "show what fills the context of the agent" },
    try_again: { tui: "try again to open the directory" },
    start_daemon: { tui: "start the daemon again" },
    themes: { tui: "choose the colors of the screen" },
    title_directory: { tui: "This directory" },
    title_answers: { tui: "Answers" },
    title_board: { tui: "Board" },
    title_context: { tui: "Context" },
    title_runs: { tui: "Runs" },
    title_usage: { tui: "Usage" },
    title_ideas: { tui: "Ideas" },
    allow_commands: { tui: "allow the commands of the project, once you have seen them" },
    title_tasks: { tui: "Tasks" },
    title_planner: { tui: "Planner" },
    find: { tui: "find a task or a text" },
    permissions: { tui: "see what connected agents ask for" },
    decisions: { tui: "see what connected agents decided" },
    end_focus_mode: { tui: "end the focus mode" },
    focus_mode: { tui: "dim the panes without the focus" },
    leave: { tui: "leave. Running work goes on in the background" },
    leave_review: { tui: "leave the review" },
    show_needing_task: { tui: "show the task that needs you" },
    accept: { tui: "accept the proposal, after a question" },
    reject: { tui: "reject the proposal. You can say why" },
    answer: { tui: "answer the question" },
    dismiss: { tui: "dismiss the question without an answer" },
    approve_approach: { tui: "approve the approach" },
    comment_on_approach: { tui: "comment on the approach" },
    retry: { tui: "try the failed work again" },
    approve: { tui: "approve and merge the work, after a question" },
    request_changes: { tui: "request changes, with all your comments" },
    reject_work: { tui: "reject the work. You can say why" },
    next_link: { tui: "go to the next link that is visible here" },
    stop_architect: { tui: "stop the architect, after a question" },
    hide_finished: { tui: "hide the finished tasks" },
    show_finished: { tui: "show the finished tasks" },
    select_task: { tui: "select a task" },
    go_to_task: { tui: "go to the selected task" },
    scroll_details: { tui: "scroll the details" },
    show_graph: { tui: "show the graph of the tasks" },
    new_task: { tui: "add a task yourself" },
    next_pane: { tui: "go to the next pane" },
    board: { tui: "show all tasks as a board" },
    hide_tasks: { tui: "hide the tasks" },
    move_in_changes: { tui: "move by line, or by page" },
    show_panes_by_review: { tui: "show the tasks and the conversation beside the review" },
    fill_width: { tui: "give the review the whole width" },
    scroll: { tui: "scroll" },
    way_back: { tui: "go back to the task from which you came" },
    close_graph: { tui: "close the graph" },
    scroll_conversation: { tui: "scroll the conversation" },
    newest_messages: { tui: "go to the first new message, or to the end" },
    copy_code: { tui: "copy the newest code of the conversation" },
    start_fresh: { tui: "let the planner start fresh with short notes" },
    discuss_idea: { tui: "discuss an idea before it becomes tasks" },
    hide_conversation: { tui: "hide the conversation" },
    move_to_answer: { tui: "move to an answer" },
    choose_answer: { tui: "choose an answer by its number" },
    switch_answer: { tui: "switch an answer on or off" },
    back_to_question: { tui: "go back to a question by its number" },
    approve_with_answer: { tui: "approve the approach with your answer" },
    send_answer: { tui: "send your answer" },
    next_question_in_list: { tui: "go on to the next question" },
    open_question: { tui: "go to the question that has no answer yet" },
    other_question: { tui: "go to the previous or the next question" },
    scroll_question: { tui: "scroll the question" },
    panes: { tui: "go to the tasks, the details or the planner" },
    usage: { tui: "show what tokens were used for" },
    choose_part: { tui: "choose a part of the map" },
    choose_row: { tui: "choose a row" },
    days: { tui: "show today, the last 7 days, or everything" },
    cached: { tui: "show or hide cached tokens in the charts" },
    open_idea: { tui: "open the conversation of the idea" },
    message_to_idea: { tui: "write to the agent of the idea" },
    describe_idea: { tui: "describe a new idea" },
    answer_in_idea: { tui: "answer the open question" },
    plan_idea: { tui: "put the draft into the plan, after a question" },
    decide_rest: { tui: "let the agent decide the rest, after a question" },
    close_idea: { tui: "close the idea without tasks, after a question" },
    open_idea_again: { tui: "open the idea again" },
    switch_in_idea: { tui: "switch between the conversation and the decisions" },
    next_question: { tui: "go to the next question" },
    scroll_settled: { tui: "scroll the questions and decisions" },
    back_to_panes: { tui: "go back to the panes" },
    back_to_ideas: { tui: "go back to the list of ideas" },
    take_back: { tui: "take the decision back from the architect" },
    hand_over: { tui: "let the architect decide" }
  },
  help_usage: {
    title: "Usage",
    amount: { tui: "what the agents report, not what you pay with a subscription" },
    at_least: { tui: "at least this, because some runs reported nothing" }
  },
  help_limits: {
    title: { tui: "Limits of your subscription" },
    label_five_hours: { tui: "5h: 61% left" },
    five_hours: { tui: "what is left of the limit for five hours" },
    label_seven_days: { tui: "7d: 63% left" },
    seven_days: { tui: "the same for seven days" },
    label_reset: { tui: "was reset" },
    reset: { tui: "the limit is new, and no agent has reported it yet" },
    label_age: { tui: "2 h ago" },
    age: { tui: "the last report from Claude. Your other programs use the same limits, so less can be left by now" }
  },
  help_states: {
    needs_answer: { tui: "an agent asked you something" },
    needs_approval: { tui: "the worker says what it will do, and waits for you" },
    needs_review: { tui: "finished, and you decide about it" },
    failed: { tui: "it goes on when you press r, or ends with c" },
    working: { tui: "a worker is on it" },
    prepares_approach: { tui: "the worker reads, and then shows you what it will do" },
    resolves_conflicts: { tui: "other merged work changed the same places, so its worker adapts it" },
    fixes_checks_after_merge: { tui: "a check fails together with other merged work" },
    fixes_check: { tui: "a check fails on the finished work itself" },
    asks_planner: { tui: "the planner looks at a question first, but you can answer too" },
    architect_decides: { tui: "you left a question to the architect. J takes it back, and you can answer, too" },
    agent_reviews: { tui: "another agent reads the changes" },
    merging: { tui: "it becomes part of choreographer/integration" },
    on_hold: { tui: "it starts only after somebody releases it with H" },
    work_paused: { tui: "the worker goes on only after you press H" },
    work_pausing: { tui: "the worker stops in a moment" },
    behind_hold: { tui: "it cannot start before that one is released and done" },
    blocked: { tui: "it needs their results" },
    held_back: { tui: "both would change the same files" },
    needs_instructions: { tui: "the planner writes them shortly before the task starts" },
    planner_prepares: { tui: "the planner writes the instructions now" },
    waits_for_worker: { tui: "it starts when a worker is free" },
    waits_for_reviewer: { tui: "an agent reviews it when one is free" },
    waits_for_merge: { tui: "approved. Work is merged one after the other" },
    paused: { tui: "nothing new starts until you press p" },
    cannot_start: { tui: "a problem or commands of the project need you first" },
    limit_reached: { tui: "it goes on by itself then. R tries it now" },
    done: { tui: "merged, or finished without changes" },
    cancelled: { tui: "you or the planner stopped it" },
    title: { tui: "States of a task" },
    symbols: { tui: "? ◆ ✗ need you, ● goes on by itself, ○ waits, ■ is on hold or paused" }
  },
  help_everywhere: {
    title: { tui: "Everywhere" },
    help: { tui: "show the keys that work where you are now. ? again shows this help, and esc closes either one" },
    board: { tui: "show all tasks as a board, or go back to the panes" },
    usage: { tui: "show what tokens were used for, or go back to the panes" },
    ideas: { tui: "discuss ideas, or go back to the panes" },
    find: { tui: "find a task by its number, words of its title or description, or a state such as running, next, on hold, paused, review, failed or merged. Below the tasks are all other texts with these words: the conversation, instructions, questions, reviews, summaries and the log. ↑ ↓ and the wheel move, enter or a click goes there, and esc closes it" },
    promote: { tui: "list the merged work that is not in your main branch yet. P again promotes it, after a question. Nothing is pushed. `choreographer promote` does the same in a shell" },
    agents_md: { tui: "while the top says that there is no AGENTS.md: A asks the planner to propose a task that writes one, and D never shows this again for the project" },
    links: { tui: "go to the next link that is visible in the pane with the focus: an address, a task such as #85, an image, or a button that copies code. enter opens it, and esc leaves" },
    images: { tui: "open the next image that is visible in the pane with the focus, in your default program. Agents open some while they work: the output, the conversation and the review show them, and a click opens one, too" },
    new_task: { tui: "add a task yourself, without the planner" },
    hold: { tui: "put the selected task on hold, or release it. If its work has begun, pause it, or let it go on. It asks for a reason, which you can leave empty. A pause of more than about an hour costs more tokens" },
    message_to_worker: { tui: "write to the worker of the selected task. A running worker stops what it is doing, reads the message and goes on. If its work waits, is paused or has failed, it reads the message when it goes on. The output and the review show all messages" },
    model: { tui: "choose the model for a task that has not started, if your settings offer several" },
    approach_first: { tui: "choose whether the worker of a task that has not started shows its approach first. The instructions of the task say what applies and why" },
    dissolve_group: { tui: "dissolve the group of the selected task. One worker does all tasks of a group together; without it, each starts on its own" },
    themes: { tui: "choose the colors of the screen. It shows each theme while you move through the list. enter or a click uses one until you quit, and esc goes back. With a, one light and one dark theme follow the background of the terminal. y copies the line that keeps the choice, for config.toml or choreographer.toml. Your own themes are in themes.toml, next to config.toml" },
    permissions: { tui: "see what connected agents, your own Claude Code or Codex sessions, may do in this project. choreographer.toml can only ask for a permission. It applies after you confirm it with enter and y, and until you revoke it with enter. It applies to every connected agent of the project. tab switches to what these agents have decided and why, where r marks one as read and a all of them" },
    pause: { tui: "pause or resume the project. While it is paused, running work is finished, nothing new starts, and the planner and the agents of ideas answer no new messages. A line at the top says so, and its button resumes, too" },
    leave: { tui: "leave: running work finishes in the background. It asks first if text is unsent" },
    try_now: { tui: "while a usage limit is reached and work waits for it: try now, because the limit can be lifted earlier. If it is still reached, the work waits again" },
    stop: { tui: "stop all work at once and leave. The work is kept, and goes on when you open the project again" },
    try_again: { tui: "while the screen says that the directory cannot be opened: try again, after you did in another terminal what it says. If the daemon was stopped, start it again" },
    allow_commands: { tui: "allow the commands of the project, after you have seen all of them. The button does the same, but asks once more" }
  },
  help_text_boxes: {
    title: { tui: "Text boxes" },
    send: { tui: "send" },
    new_line: { tui: "new line. shift+enter and alt+enter do the same, if the terminal reports them" },
    own_editor: { tui: "write the text in your own editor, from VISUAL or EDITOR in your shell. Save and close it, and the text is in the box. Only enter sends it" },
    leave: { tui: "leave the box and keep the text. A click on something else does the same" },
    label_unsent: { tui: "✎ unsent" },
    unsent: { tui: "the key that opened the box, or a click, continues the text" },
    empty: { tui: "clear the box, which also discards the draft" },
    undo: { tui: "undo and redo. ctrl+shift+z is redo, too" },
    move: { tui: "move. With alt or ctrl by word, and with shift they select" },
    line_ends: { tui: "start and end of the line. With ctrl, of the text" },
    remove_word: { tui: "remove a word" },
    label_drag_file: { tui: "drag a file" },
    drag_file: { tui: "add an image to a message, as PNG, JPEG, GIF or WebP, up to 10 MB each and 10 for a message" },
    paste_image: { tui: "add the image from the clipboard. Text is pasted with the key of the terminal" },
    label_image: { tui: "[image 1: … ✗]" },
    image: { tui: "an image of the message. A click removes it, and so does backspace at the start of the text, the last one first" },
    scroll: { tui: "scroll the text beside the box" },
    label_mouse: { tui: "mouse" },
    mouse: { tui: "click to set the cursor, drag to select" }
  },
  help_ideas: {
    title: { tui: "Ideas: discuss something before it becomes tasks" },
    plan_command: { tui: "at the start of a message to the planner, begins an idea with the rest of the text. It has an agent and a conversation of its own, and changes nothing in the plan" },
    write: { tui: "write to it. In a small window, enter first opens its conversation" },
    close: { tui: "close the idea without tasks, after a question, and open it again" },
    answer: { tui: "answer its open question with the same list as for the planner, go to the next question, or dismiss one without an answer" },
    hand_over: { tui: "let the architect decide the open question, or take it back. It works as for a proposal" },
    decide_rest: { tui: "let the agent decide the rest, after a question: it decides what is open and drafts the tasks. Nothing is in the plan yet" },
    label_decision: { tui: "✓ ... (you)" },
    decision: { tui: "a decision, and who made it: you or the agent. [ and ] scroll the questions, the decisions and the draft" },
    plan: { tui: "put the draft of the idea into the plan, after a question. In a draft, 1 is one of its own tasks and #12 one of the plan. (new), (changed) and (removed) say what is different since you wrote last" },
    stop_architect: { tui: "stop the architect while it is asked, after a question" },
    ask_architect: { tui: "begins a message to the architect, and the agent waits. It also works in the first message of a new idea" },
    tasks: { tui: "select one of the tasks that came from the idea, and open it" },
    switch: { tui: "in a small window, switch between the conversation and the questions, decisions and draft" },
    scroll: { tui: "scroll the conversation. G goes to its newest messages" },
    waiting: { tui: "at the bottom of the screen: the agent of an idea answered, asks something, has a draft for you or failed" },
    back: { tui: "go back. A text that you have not sent stays with its idea" }
  },
  help_board: {
    title: { tui: "Board: every task as a card in the column of its stage" },
    on_hold: { tui: "does not start until it is released with H. Below are the tasks that wait for it" },
    next: { tui: "all coming tasks in the order in which they will probably start, and what each one waits for. Work that was interrupted comes first" },
    label_order: { tui: "1st, 2nd" },
    order: { tui: "the place of a task in this order. The number after it is that of the task" },
    working: { tui: "agents work on it, review it or merge it" },
    needs_you: { tui: "a question, an approach, a review or a failure" },
    done: { tui: "the highest number is at the top" },
    move: { tui: "move between cards and columns. h j k l do the same" },
    open: { tui: "show the card in the panes, where you can decide about it" },
    label_drag_card: { tui: "drag a card" },
    drag_card: { tui: "in Next or On hold, change when its task starts. A line shows where it will be, and below the board is why it cannot go further. esc cancels" },
    move_card: { tui: "the same with the selected card, by one place" },
    graph: { tui: "close the board and show the graph" },
    panes: { tui: "close the board and go to that pane" }
  },
  help_used: {
    title: { tui: "What tokens and dollars were used for" },
    label_new_context: { tui: "new context" },
    new_context: { tui: "what the agents read for the first time. Together with the output, it decides about the bars and the order" },
    label_output: { tui: "output" },
    output: { tui: "what the agents wrote, including their thoughts" },
    label_cached: { tui: "cached" },
    cached: { tui: "what they read again. These are many more tokens, but each costs much less. c adds them to the charts" },
    label_steps: { tui: "steps" },
    steps: { tui: "how often the agent called its model. It reads everything again each time, so many steps mean many cached tokens. Codex does not report them" },
    at_least: { tui: "at least this, because some runs were cut off, go on or reported nothing" },
    move: { tui: "move in the list or in the map" },
    days: { tui: "today, the last 7 days, or everything" },
    dollars: { tui: "switch between tokens and dollars. These are list prices reported by Claude, and with a subscription not your bill. The cost of Codex is unknown" },
    milestones: { tui: "switch between tasks and milestones" },
    map: { tui: "switch between the list and the map, in which each task is as large as its share" },
    chart: { tui: "choose a column of the chart to see its exact numbers. In the list, ← → do the same. A click does, too" },
    open: { tui: "show the tasks of a milestone, the runs of a task or of the planner, and from there the task itself. A click does the same" },
    context: { tui: "in the runs of a task or of the planner: show what fills the context of the agent, and the largest files and results in it" },
    other_session: { tui: "in that view: the previous or the next session. A session can have several runs" },
    estimated: { tui: "estimated from the length of the text. The size of the whole context is measured, but Codex does not report it" },
    back: { tui: "go back step by step, and then close the view" },
    close: { tui: "close the view" }
  },
  help_panes: {
    title: { tui: "Panes" },
    focus: { tui: "focus the tasks, the details or the planner" },
    select: { tui: "select a task, or scroll the other panes" },
    label_finished: { tui: "▸ 12 finished" },
    finished: { tui: "the finished tasks of a milestone. A click shows and hides them" },
    open: { tui: "in the tasks, open the selected one. On a line of finished tasks, both keys show and hide them" },
    scroll: { tui: "scroll the details, or the conversation" },
    hide: { tui: "hide or show the tasks, or the conversation" },
    focus_mode: { tui: "switch the focus mode on or off: the pane with the focus keeps its colors, and the others are dimmed, the one under the mouse less. It needs 24-bit colors and lasts until you quit. `focus_mode = true` in config.toml turns it on at the start" },
    width: { tui: "make the pane with the focus wider or narrower. The middle takes from both sides. In the picture of the graph, they zoom" },
    normal_width: { tui: "back to the normal widths. Widths and hidden panes are kept for the next start" }
  },
  help_conversation: {
    title: { tui: "The conversation with the planner" },
    write: { tui: "write to the planner, like m" },
    message: { tui: "a message. Yours are on the right. The planner, the architect and connected agents are on the left. The name and the time are above the first of several in a row" },
    ask_architect: { tui: "begins a message that the architect answers instead of the planner, if config.toml or choreographer.toml has [roles.architect]. The planner stays quiet until you write to it, and then gets everything that you and the architect said" },
    label_sending: { tui: "○ Sending" },
    sending: { tui: "your message is on its way" },
    label_sent: { tui: "✓ Sent" },
    sent: { tui: "it is stored, and the planner reads it next" },
    label_read: { tui: "✓✓ Read" },
    read: { tui: "the planner works with it" },
    label_not_sent: { tui: "✗ Not sent" },
    not_sent: { tui: "it did not arrive. m, or a click, opens the text again" },
    events: { tui: "something happened: merged, failed, it needs you, cancelled, or something else. Click the number of a task to open it" },
    newest: { tui: "go to the first new message, or to the end. The button below the messages does the same, and is there while you read further up" },
    stop_architect: { tui: "while the architect is asked: stop it, after a question. Its answer is lost, and if the planner asked, it goes on without the advice. In an idea, it does the same" },
    start_fresh: { tui: "start fresh, after a question: the planner writes short notes and goes on with them, which costs less than a long session. Good before a long break. The conversation stays visible" }
  },
  help_details: {
    title: { tui: "Details: the selected task, in the middle" },
    next_view: { tui: "next view: output, changes so far, progress, approach, instructions, review, graph" },
    open_all: { tui: "in the output, open all long results and diffs, or close them" },
    graph: { tui: "graph of the open tasks, or back to the details" },
    finished: { tui: "in the graph, show the finished tasks, too, or hide them" },
    picture: { tui: "in the graph, switch between the picture and the text, if the terminal can show pictures" },
    fill_window: { tui: "in the graph, give it the whole window, or bring back the panes. esc does that, too" },
    zoom: { tui: "in the picture of the graph, zoom in, zoom out, or show everything again. The wheel zooms to the pointer, dragging moves the picture, and shift with the wheel moves it sideways" },
    select: { tui: "in the graph, select a task" },
    open: { tui: "answer the question, or review finished work. In the graph, show the task" },
    links: { tui: "move through the tasks under Needs, Waits for and Needed by. enter opens the selected one, and esc leaves the list" },
    way_back: { tui: "back to the task from which you opened this one, also over several steps" },
    label_images: { tui: "Images" },
    images: { tui: "what a task shows its worker and reviewers. While you see the instructions of a task, a dragged file or ctrl+v adds an image. A click opens one, and so do [ or ] and enter. Its ✗, or x after [ or ], removes it, after a question. Without a selected image, x rejects finished work" },
    cancel: { tui: "cancel the work as long as it is not finished" },
    reject: { tui: "reject finished work, from every view. With a selected image, remove that image" },
    label_long_title: { tui: "long title" },
    long_title: { tui: "in a low pane, the instructions start with the whole title" },
    back: { tui: "go back step by step, and then to the activity of the project" }
  },
  help_proposal: {
    title: { tui: "Proposal to change the plan" },
    decide: { tui: "accept or reject it" },
    hand_over: { tui: "let the architect decide, if there is one. It works at once, and also for a question. J again takes it back. If the architect leaves it to you, its advice is above the answers" },
    put_aside: { tui: "decide later. o shows it again" }
  },
  help_approach: {
    title: { tui: "Approach: what a worker will do, before it changes anything" },
    approve: { tui: "approve it, and the worker starts. If it has questions, you answer them first in a list, whose last step approves" },
    comment: { tui: "comment on it. The worker gets the comment with the answers that you have chosen so far, and writes a new version. You cannot approve while a comment is unsent" },
    scroll: { tui: "scroll it, also below the list of its questions" },
    cancel: { tui: "cancel the work" }
  },
  help_so_far: {
    title: { tui: "Changes so far: everything that unfinished work has changed" },
    move: { tui: "move by line or by file, like in a review. You can comment when it is finished" },
    new: { tui: "new since you last looked. It goes away when you leave the view and come back" }
  },
  help_review: {
    title: { tui: "Review of finished work" },
    width: { tui: "show the tasks and the conversation beside the review, or give it the whole width again. It has the whole width when you open it, and the panes come back when you leave it" },
    move: { tui: "move by line, when the details have the focus. page up/down moves faster" },
    files: { tui: "previous or next file, when the details have the focus" },
    files_everywhere: { tui: "the same, from every pane" },
    outline: { tui: "list the changed files, with the functions and types that were added (+), changed (~) or removed (-) in Rust, Ruby, Python, JavaScript and TypeScript. enter or a click jumps there, and esc goes back" },
    label_images: { tui: "Images" },
    images: { tui: "what the workers and reviewers of this work opened, such as screenshots, the newest first. e shows all of them, or only the first row again, and I opens one" },
    advised: { tui: "what a connected agent recommends, at the top of the review. It is no decision: you decide" },
    comment: { tui: "comment on the line" },
    request_changes: { tui: "send your comments and request changes, from every view" },
    approve: { tui: "approve and merge. This is not possible while there are comments" },
    reject: { tui: "reject the work, from every view. You can say why. Its branch is kept, comments are not sent, and the task is on hold until you release it with H" },
    leave: { tui: "leave, and discard your comments after a question. They are kept if you only go to something else" }
  },
  help_copy: {
    title: { tui: "Copy text" },
    label_button: { tui: "Copy" },
    button: { tui: "the button above a block of code copies all of it, exactly as it was written" },
    newest_code: { tui: "copy the newest code of the conversation. For other code, go to its button with L" },
    label_drag: { tui: "drag" },
    drag: { tui: "select text in the conversation, the details or a review. It is copied when you release the button. Go beyond the edge of the pane to scroll" },
    label_double_click: { tui: "double click" },
    double_click: { tui: "copy a word, a path or an option. A third click copies the whole line" },
    remove_selection: { tui: "remove the selection" },
    text_box: { tui: "copy what is selected in a text box. Without a selection, it leaves" },
    label_nothing_arrives: { tui: "nothing arrives" },
    nothing_arrives: { tui: "the terminal must allow programs to write to the clipboard, see docs/tui.md. Otherwise select with the terminal, see below" }
  },
  help_mouse: {
    title: { tui: "Mouse" },
    label_move: { tui: "move" },
    move: { tui: "what a click would press is a little brighter, and the pointer changes its shape if the terminal can do that" },
    label_click: { tui: "click" },
    click: { tui: "panes, tasks, cards, lines of a review, boxes of the graph, and every button. ▸ marks what is open" },
    label_click_again: { tui: "click again" },
    click_again: { tui: "open what is selected. In a review, wait a moment, because a double click selects a word" },
    label_click_lines: { tui: "click + 34 lines" },
    click_lines: { tui: "in the output, open this result. A click on its title or on show less closes it" },
    label_click_row: { tui: "click a row →" },
    click_row: { tui: "in the details, open a task that this one needs or that needs it. The button Back to leads back, until you select another task elsewhere" },
    label_click_link: { tui: "click a link" },
    click_link: { tui: "open it in the browser. If its text is not the address, you see the address first and are asked" },
    label_with_terminal: { tui: "with the terminal" },
    link_with_terminal: { tui: "its own key and click open a link, too. You may have to hold shift as well" },
    label_wheel: { tui: "wheel" },
    wheel: { tui: "scroll what is under the mouse, or move in a list, also while you write" },
    label_drag_bar: { tui: "drag ▐" },
    drag_bar: { tui: "scroll with the bar at the right edge. A click on the bar beside the handle moves it there. At the end, the conversation and the output follow new lines again" },
    long_line: { tui: "at the left edge of a review, a long line goes on there. The arrows, page up/down and the wheel show the rest. Shift and the wheel stay in this line" },
    label_drag: { tui: "drag" },
    drag: { tui: "move the graph. Shift and the wheel move it sideways" },
    label_drag_border: { tui: "drag ┃" },
    drag_border: { tui: "move the border between two panes. A double click brings back the normal width" },
    hide_pane: { tui: "in the title of a pane, hide it. At the edge of the screen, show it again" },
    select_with_terminal: { tui: "hold shift, or option or fn in some terminals, to select whole lines of the screen" }
  },
  questions: {
    stop_with_unsent: { tui: "Stop all work, leave, and discard your unsent text?" },
    yes_stop_all: { tui: "Yes, stop and leave" },
    no: { tui: "No" },
    stop: { tui: "Stop all work in this project and leave?" },
    leave: { tui: "Leave and discard your unsent text?" },
    yes_leave: { tui: "Yes, leave" },
    no_stay: { tui: "No, stay" },
    yes_cancel: "Yes, cancel it",
    no_keep: "No, keep it",
    dismiss: "Dismiss this question without an answer? The planner is told.",
    yes_dismiss: "Yes, dismiss it",
    leave_review: { tui: "Leave the review and discard your comments?" },
    yes_drop_comments: { tui: "Yes, discard them" },
    yes_accept: { tui: "Yes, accept" },
    yes_approve: { tui: "Yes, approve" },
    yes_start_fresh: "Yes, start fresh",
    no_go_on: "No, keep the session",
    yes_stop_architect: "Yes, stop it",
    no_wait: "No, wait for it",
    take_back: "Take this back? The architect also has something else to decide or to answer here, and that stops, too.",
    yes_take_back: "Yes, stop all of it",
    yes_open: { tui: "Yes, open it" },
    close_idea: "Close this idea without tasks? You can open it again.",
    yes_close_idea: "Yes, close it",
    no_keep_open: "No, keep it open",
    dismiss_in_idea: "Dismiss this question without an answer? The agent is told.",
    decide_rest: "Let the agent decide the rest? This ends the discussion: the agent withdraws its questions, decides what is open and drafts the tasks. Nothing is in the plan yet.",
    yes_decide_rest: "Yes, let it decide",
    yes_plan_idea: "Yes, put it into the plan",
    yes_remove: { tui: "Yes, remove it" },
    allow_command: { tui: "Allow this command of choreographer.toml?" },
    yes_allow: { tui: "Yes, allow" },
    yes_promote: { tui: "Yes, promote" },
    title: { tui: "Please answer first" }
  },
  deciding: {
    write_answer: { tui: "Write your answer in the box below." },
    write_answer_short: { tui: "Write your answer below." },
    write_changes: { tui: "Write in the box below what the worker has to change." },
    write_changes_short: { tui: "Write below what has to change." },
    write_approach_short: { tui: "Write below what has to be different." },
    write_pause: { tui: "Write in the box below why you pause this work. You can leave it empty." },
    write_pause_short: { tui: "Write below why you pause this." },
    write_work_rejection: { tui: "Write in the box below why you reject this work. You can leave it empty." },
    write_rejection_short: { tui: "Write below why you reject this." },
    write_rejection: { tui: "Write in the box below why you reject this. You can leave it empty." },
    accepted: { tui: "Accepted. The tasks start as soon as they can." },
    rejected: { tui: "Rejected. The plan stays as it is." },
    planner_answered: { tui: "Answered. The planner reads it." },
    answered_while_paused: { tui: "Answered. The work is paused, and goes on after you resume it with H." },
    approach_approved_while_paused: { tui: "Approved. The work is paused, and goes on after you resume it with H." },
    approach_commented_while_paused: { tui: "Sent. The work is paused, and goes on after you resume it with H." },
    answered: { tui: "Answered. The worker goes on." },
    approach_approved: { tui: "Approved. The worker starts the work when it is its turn." },
    approach_commented: { tui: "Sent. The worker writes a new version of its approach." },
    dismissed: { tui: "Dismissed. The planner is told." },
    approved_and_done: { tui: "Approved. It is done." },
    approved_but_misfit: { tui: "It does not fit the merged work any more. Its worker adapts it." },
    approved: { tui: "Approved. It is being merged." },
    changes_requested: { tui: "Sent. The worker makes the changes." },
    retried: { tui: "It is tried again when a worker is free." },
    cancelled: { tui: "Cancelled. Its branch is kept." },
    work_rejected: { tui: "Rejected. Its branch is kept." },
    work_rejected_1_task: { tui: "Rejected. The task is on hold until you release it with H." },
    work_rejected_many_tasks: { tui: "Rejected. Its tasks are on hold until you release each of them with H." },
    nothing_else: { tui: "Nothing else needs you now." },
    nothing_else_short: { tui: "Nothing else needs you." },
    project_needs_you: { tui: "The project still needs you. See the top of the screen." },
    project_needs_you_short: { tui: "See the top of the screen." },
    planner_question: { tui: "The planner waits for your answer. Read the question below, then answer it." },
    question_short: { tui: "Read the question, then answer it." },
    work_paused: { tui: "This work is paused. The worker goes on only after you resume it with H." },
    not_connected: { tui: "There is no connection to the daemon, so you cannot decide now.", web: "You can decide when the page is connected." },
    architect_decides: { tui: "You can wait for it, take it back, or decide yourself." },
    architect_decides_short: { tui: "You can still decide yourself." },
    proposal_short: { tui: "Read it, then accept or reject it." },
    misfit_short: { tui: "The reason is below." },
    only_reject: "It cannot be accepted, only rejected.",
    unsent_comment_short: { tui: "Send your comment." },
    unsent_comment: "You have an unsent comment. Send it, or clear the text box to approve.",
    failure_short: { tui: "Try again, or cancel this work." },
    changes_being_read: "The changes are still being loaded.",
    changes_not_seen: "Before you have seen them, you can only reject the work.",
    comments_short: { tui: "Send your comments." },
    has_comments: { tui: "You cannot approve while there are comments. Rejecting does not send them." },
    has_unsent_text: { tui: "You cannot approve while you have unsent text. Rejecting does not send it." },
    review_short: { tui: "Approve, ask for changes, or reject." },
    stopped_work: { web: "The project is stopped. Start it to decide about this work." },
    work_gone: { web: "This work is not in the open project any more." }
  },
  notifications: {
    proposal: { tui: "New plan" },
    question: { tui: "Question" },
    approach: { tui: "Approach" },
    planner_question: { tui: "Planner asks" },
    idea_question: { tui: "Question about an idea" },
    idea_draft: { tui: "Draft" },
    review: { tui: "Review" },
    failure: { tui: "Failed" },
    commands: { tui: "Allow commands: choreographer.toml wants to run some" }
  },
  task_links: {
    on_hold: { tui: "Waits for what is on hold" },
    together: { tui: "Done together with", web: "Done together by one worker" },
    needs: "Needs",
    waits_for: { tui: "Waits for" },
    needed_by: "Needed by"
  },
  theme_list: {
    replace_in_project: { tui: "replace the theme in choreographer.toml, which applies before config.toml:" },
    replace_global: { tui: "replace the theme in config.toml for all projects, or add a line to choreographer.toml for this one, above the first [table]:" },
    add: { tui: "add a line to config.toml for all projects, or to choreographer.toml for this one, above the first [table]:" },
    copied_replace_in_project: { tui: "Copied. Replace the theme in choreographer.toml with it" },
    copied_replace_global: { tui: "Copied. Replace the one in config.toml, or put it on top of choreographer.toml" },
    copied_add: { tui: "Copied. Add it to config.toml or choreographer.toml, above the first [table]" }
  },
  places: {
    inbox: { web: "Inbox" },
    plan: { web: "Plan" },
    chat: { web: "Chat" },
    files: { web: "Files" },
    label: { web: "Places" }
  },
  connection: {
    no_answer_try_again: { web: "The server did not answer. Try again." },
    no_answer_text_kept: { web: "The server did not answer. What you wrote is still here. Try again." },
    no_answer: { web: "The server did not answer." },
    unexpected_answer: { web: "The server gave an unexpected answer." },
    cannot_send: { web: "You can send it when the page is connected." },
    connecting_old: { web: "Connecting... This may be old." },
    connecting: { web: "Connecting..." },
    connected: { web: "Connected" },
    other_version: { web: "The daemon has another version. End `choreographer web` and start it again." },
    no_daemon: { web: "The daemon is not running. It starts when you open Choreographer on your computer." },
    unexpected_daemon_answer: { web: "The daemon gave an unexpected answer." }
  },
  architect: {
    thinking: "The architect is thinking",
    waiting: "Waiting for the architect",
    stop_label: { web: "Stop the architect" },
    stopping: { web: "Stopping..." },
    decides_button: { web: "The architect decides" },
    decides: "The architect decides this",
    read_decision_button: { web: "Read what was decided" }
  },
  attaching: {
    add_button: { web: "Add images" },
    photos_button: { web: "Photos" },
    camera_button: { web: "Camera" },
    images: { web: "Images of this message" }
  },
  code_blocks: {
    copy_button: { web: "Copy code" },
    copied: { web: "Copied" },
    not_copied: { web: "Could not copy. Select the text instead." }
  },
  failed: {
    title: { web: "Failed" },
    not_here: { web: "Loading the failed work..." },
    no_reason: { web: "The reason is not known." },
    not_failed: { web: "This work is no longer marked as failed." }
  },
  views: {
    label: { web: "Views" },
    graph: { web: "Graph" },
    list: { web: "List" }
  },
  start_fresh: {
    stopped: { web: "The project is stopped. Start it to let the planner start fresh." },
    no_answer: { web: "The server did not answer. Check the conversation before you try again." },
    title: { web: "Start fresh" },
    paused: { web: "The project is paused. Resume it to let the planner start fresh." },
    starts: { web: "The planner starts fresh now." },
    impossible: { web: "The planner cannot start fresh now." }
  },
  projects: {
    unknown: { web: "Project" },
    title: { web: "Projects" },
    empty: { web: "No projects yet." },
    how_to_open: { web: "Open one with Choreographer on your computer." },
    not_open: { web: "This project is not open any more." },
    not_known: { web: "Choreographer does not know this project." }
  },
  inbox: {
    what_it_shows: { web: "What the Inbox shows" },
    all_projects_button: { web: "All projects" },
    empty: { web: "Nothing needs you." },
    empty_in_all: { web: "Nothing waits in your open projects." },
    not_open_here: { web: "No project is open on this device." },
    none_open: { web: "No project is open." },
    choose_project: { web: "Choose one to see what needs you." },
    show_projects_button: { web: "Show the projects" },
    decide_in_tui: { web: "Cards without › can only be decided in the TUI." }
  },
  limits: {
    stopped: { web: "The project is stopped. Start it to see the limits." },
    not_here: { web: "Loading the limits..." },
    unknown: { web: "No limits are known: only Claude reports them, with a subscription and while agents work." }
  },
  notification_settings: {
    title: { web: "Notifications" },
    test_button: { web: "Send a test in 10 seconds" },
    about_test: { web: "Lock your phone after you tap." },
    turning_on: { web: "Turning on..." },
    turning_off: { web: "Turning off..." },
    asking_server: { web: "Checking whether notifications are on..." },
    ended: { web: "The subscription has ended. Turn it on again." },
    test_waits: { web: "The test is sent in a few seconds. Lock your phone now." },
    test_accepted: { web: "The push service accepted the test. If nothing arrives, look at the notification settings of your phone and browser." },
    is_on: { web: "On for this device. Only projects that you opened since `choreographer web` was started send any." },
    is_off: { web: "Get a notification on this device when something needs you. Only projects that you opened since `choreographer web` was started send any." },
    no_push_service: { web: 'Your browser could not reach its push service. In Brave, turn on "Use Google services for push messaging" under Settings, Privacy and security. Then close Brave completely and open it again.' },
    not_ready: { web: "The page is not ready for this yet. Close it, open it again, and try once more." },
    blocked: { web: "Notifications are blocked for this page. Allow them in the site settings of your browser, then turn this on again." },
    not_allowed: { web: "Notifications were not allowed. Turn them on again and choose Allow." },
    at_localhost: { web: "Not available at localhost. Open the page through Tailscale." },
    not_installed: { web: "Add this page to your home screen first, and open it from there." },
    unsupported: { web: "This browser cannot receive notifications." },
    unknown_service: { web: "Choreographer does not know the push service of this browser." },
    test_title: { web: "Notifications work" },
    test_text: { web: "This is a test from Choreographer." },
    not_wanted: { web: "Notifications are off for this device." },
    unreached: { web: "Your computer could not reach the push service." }
  },
  pairing: {
    wrong_code: { web: "This code is wrong or not valid any more. Press enter in the terminal for a new one." },
    not_reached: { web: "The server cannot be reached." },
    connect_button: { web: "Connect this device" }
  },
  images: {
    not_kept: { web: "This image is no longer available." },
    not_in_conversation: { web: "This image is not in the conversation any more." },
    not_in_message: { web: "This image is not in your message any more." },
    previous_button: { web: "Previous image" },
    next_button: { web: "Next image" },
    download_button: { web: "Download" },
    loading: { web: "Loading the image" },
    not_on_computer: { web: "An image is not on your computer any more. Send the message again." }
  },
  run_button: {
    pause: { web: "Pause" },
    pausing: { web: "Pausing..." },
    resume: { web: "Resume" },
    resuming: { web: "Resuming..." },
    start: { web: "Start" },
    starting: { web: "Starting..." },
    no_answer: { web: "The server did not answer. Check the state before you try again." }
  },
  unreached: {
    title: { web: "Your computer cannot be reached" },
    check: { web: "Check this:" },
    tailscale: { web: "Tailscale is connected on this phone." },
    computer: { web: "Your computer is awake and online." },
    tries_again: { web: "This page tries again by itself." },
    trying: { web: "Trying..." }
  }
};

// src/states.module.css
var good = "states_good";
var bad = "states_bad";
var working = "states_working";
var you = "states_you";
var rest = "states_rest";
var old = "states_old";

// src/status.ts
var COLORS = {
  good,
  warning: you,
  bad,
  quiet: rest
};
var TEXTS = {
  good,
  bad,
  working,
  you,
  rest,
  hold: rest
};
function colorOf(icon2) {
  return TEXTS[SIGNS[icon2][0]];
}
var STATES = {
  active: ["good", "active"],
  draining: ["warning", "finishing current work"],
  idle: ["quiet", "idle"],
  paused: ["warning", "paused"],
  stopped: ["quiet", "stopped"]
};
function stateOf({ state: state9, runs, max_workers }) {
  return `${STATES[state9][1]}, ${runs} of ${max_workers} workers`;
}
var startsRuns = ({ state: state9, problem: problem9 }) => state9 === "active" && !problem9;
function nameOf2(project2) {
  return project2.path.split("/").pop() || project2.path;
}
var needYou = (count7) => count7 === 1 ? "needs you" : "need you";
function status(connection, { last: last2, project: project2, projects }) {
  const isKnown = project2 || projects;
  const isOld = isKnown ? " What you see may be old." : "";
  if (connection === "lost") return ["bad", `Not connected.${isOld} Trying again...`];
  if (connection !== "connected" || !last2 || isOpening(last2)) {
    return ["quiet", isKnown ? texts_default2.connection.connecting_old.web : texts_default2.connection.connecting.web];
  }
  const problem9 = problemIn(last2);
  return problem9 ? [problem9[0], `${problem9[1]}${isOld}`] : ["good", texts_default2.connection.connected.web];
}
function isEmpty({ last: last2, projects, overview, sections }) {
  return !projects && !overview && !sections && !(last2 && problemIn(last2));
}
function isOpening(message3) {
  return message3.type === "project" && !message3.overview && message3.project.state !== "stopped";
}
function problemIn(message3) {
  switch (message3.type) {
    case "failed":
      return ["bad", message3.message];
    case "no_daemon":
      return message3.reason === "incompatible" ? ["bad", texts_default2.connection.other_version.web] : ["warning", texts_default2.connection.no_daemon.web];
    default:
      return void 0;
  }
}

// src/known.ts
var PREFIX = "known ";
var LIST = `${PREFIX}projects`;
var LAST = `${PREFIX}last`;
var WAITING = `${PREFIX}waiting`;
var LIMITS = `${PREFIX}limits`;
var keyOf = (project2) => `${PREFIX}project ${project2}`;
var THEME = "theme";
var answersKeyOf = (project2) => `${PREFIX}answers ${project2}`;
var draftsKeyOf = (project2) => `${PREFIX}drafts ${project2}`;
var themeKeyOf = (project2) => `${PREFIX}theme ${project2}`;
var PAUSE = 1e3;
var ANY = void 0;
var isIcon = (value) => typeof value === "string" && Object.hasOwn(SIGNS, value);
var PROJECT = { id: 0, path: "", state: "", runs: 0, max_workers: 0 };
var NEED = { icon: isIcon, words: "", about: ANY, tasks: [0], title: "", since: ANY };
var OVERVIEW = {
  needs: [NEED],
  with_architect: [NEED],
  agents: [{ icon: isIcon, tasks: [0], name: "", does: "", work: ANY, task: ANY, steps: ANY, time: ANY }]
};
var ITEM = { icon: isIcon, title: "", words: [{ type: "" }], work: ANY, task: ANY, time: ANY };
var SKETCH = { proposal: 0, task: 0, title: "", after: ANY };
var SECTIONS = [{ key: "", title: "", open: [ITEM], finished: [ITEM], sketches: [SKETCH], proposal: ANY }];
function isLike(value, sample) {
  if (sample === ANY) return value !== void 0;
  if (typeof sample === "function") return sample(value);
  if (Array.isArray(sample)) return Array.isArray(value) && value.every((one) => isLike(one, sample[0]));
  if (typeof sample !== "object" || sample === null) return typeof value === typeof sample;
  if (typeof value !== "object" || value === null) return false;
  return Object.entries(sample).every(([key2, one]) => isLike(value[key2], one));
}
var isProject = (value) => isLike(value, PROJECT) && Object.hasOwn(STATES, value.state);
function read(key2) {
  try {
    const value = JSON.parse(localStorage.getItem(key2) ?? "{}");
    return typeof value === "object" && value !== null ? value : {};
  } catch {
    return {};
  }
}
function knownWaiting() {
  const { projects } = read(WAITING);
  return isLike(projects, [{ project: 0, name: "", needs: [NEED], with_architect: [NEED] }]) ? projects : void 0;
}
var orNull = (sample) => (value) => value === null || isLike(value, sample);
var isLevel = (value) => ["good", "warning", "bad", "quiet"].includes(value);
var LIMIT = { name: "", left: orNull(0), is_reached: true, words: "", level: isLevel, resets_at: orNull(0), reported_at: 0 };
var limits;
function knownLimits() {
  const windows = limits ?? read(LIMITS).windows;
  if (isLike(windows, [LIMIT])) limits = windows;
  return limits;
}
function keepLimits(windows) {
  limits = windows;
  try {
    localStorage.setItem(LIMITS, JSON.stringify({ windows }));
  } catch {
    localStorage.removeItem(LIMITS);
  }
}
function known(project2) {
  write();
  const { projects } = read(LIST);
  const list9 = Array.isArray(projects) && projects.every(isProject) ? projects : void 0;
  if (project2 === null) return { projects: list9 };
  const kept = read(keyOf(project2));
  const listed2 = list9?.find((one) => one.id === project2);
  const found2 = listed2 ?? (isProject(kept.project) && kept.project.id === project2 ? kept.project : void 0);
  if (!found2) return {};
  return {
    project: found2,
    overview: isLike(kept.overview, OVERVIEW) ? kept.overview : void 0,
    sections: isLike(kept.sections, SECTIONS) ? kept.sections : void 0
  };
}
function lastOpened() {
  const { project: project2 } = read(LAST);
  return Number.isSafeInteger(project2) ? project2 : void 0;
}
function keepLastOpened(project2) {
  try {
    localStorage.setItem(LAST, JSON.stringify({ project: project2 }));
  } catch {
    localStorage.removeItem(LAST);
  }
}
function knownSeen(project2) {
  const seen2 = read(answersKeyOf(project2));
  return isLike(Object.values(seen2), [0]) ? seen2 : {};
}
function keepSeen(project2, seen2) {
  try {
    localStorage.setItem(answersKeyOf(project2), JSON.stringify(seen2));
  } catch {
  }
}
var SEEN_DRAFT = { parts: [{ key: "", mark: "", title: "" }], planned: 0 };
function knownDraft(project2, idea) {
  const seen2 = read(draftsKeyOf(project2))[idea];
  return isLike(seen2, SEEN_DRAFT) ? seen2 : void 0;
}
function keepSeenDraft(project2, idea, seen2) {
  const key2 = draftsKeyOf(project2);
  try {
    localStorage.setItem(key2, JSON.stringify({ ...read(key2), [idea]: seen2 }));
  } catch {
  }
}
var FILES_VIEW = "files view";
function knownFilesView() {
  const { view } = read(FILES_VIEW);
  return view === "tree" || view === "columns" ? view : void 0;
}
function keepFilesView(view) {
  try {
    localStorage.setItem(FILES_VIEW, JSON.stringify({ view }));
  } catch {
  }
}
var SCOPE = "inbox scope";
function knownScope() {
  return read(SCOPE).scope === "current" ? "current" : "all";
}
function keepScope(scope2) {
  try {
    localStorage.setItem(SCOPE, JSON.stringify({ scope: scope2 }));
  } catch {
  }
}
var GRAPH_MODE = "graph mode";
function knownGraphMode() {
  const { mode } = read(GRAPH_MODE);
  return mode === "rows" || mode === "boxes" ? mode : void 0;
}
function keepGraphMode(mode) {
  try {
    localStorage.setItem(GRAPH_MODE, JSON.stringify({ mode }));
  } catch {
  }
}
var themes = /* @__PURE__ */ new Map();
function readTheme(key2) {
  const kept = themes.get(key2) ?? read(key2);
  const isLook = (look) => look === null || isLike(look, { is_light: true, colors: {} });
  const { light: light2, dark: dark2 } = kept;
  return isLook(light2) && isLook(dark2) ? kept : void 0;
}
function knownTheme(project2) {
  return (project2 === null ? void 0 : readTheme(themeKeyOf(project2))) ?? readTheme(THEME);
}
function keepTheme(project2, theme) {
  const key2 = project2 !== null && theme.is_of_project ? themeKeyOf(project2) : THEME;
  if (project2 !== null && key2 === THEME) {
    themes.delete(themeKeyOf(project2));
    localStorage.removeItem(themeKeyOf(project2));
  }
  themes.set(key2, theme);
  try {
    localStorage.setItem(key2, JSON.stringify(theme));
  } catch {
    localStorage.removeItem(key2);
  }
}
var unwritten = /* @__PURE__ */ new Map();
var timer2;
function write() {
  clearTimeout(timer2);
  timer2 = void 0;
  if (isPaired()) {
    for (const [key2, value] of unwritten) {
      try {
        localStorage.setItem(key2, JSON.stringify(value));
      } catch {
        localStorage.removeItem(key2);
      }
    }
  }
  unwritten.clear();
}
function keepWaiting(projects) {
  unwritten.set(WAITING, { projects });
  timer2 ??= setTimeout(write, PAUSE);
}
function keep(project2, { projects, project: one, overview, sections }) {
  if (project2 === null) {
    if (!projects) return;
    unwritten.set(LIST, { projects });
    const keys = /* @__PURE__ */ new Set([LIST, WAITING, LIMITS, ...projects.flatMap(({ id }) => [keyOf(id), themeKeyOf(id), answersKeyOf(id), draftsKeyOf(id)])]);
    if (projects.some(({ id }) => id === lastOpened())) keys.add(LAST);
    forget((key2) => !keys.has(key2));
  } else {
    unwritten.set(keyOf(project2), { project: one, overview, sections });
  }
  timer2 ??= setTimeout(write, PAUSE);
}
function forget(isGone) {
  for (const key2 of [...unwritten.keys(), ...themes.keys(), ...Object.keys(localStorage)]) {
    if (!key2.startsWith(PREFIX) || !isGone(key2)) continue;
    unwritten.delete(key2);
    themes.delete(key2);
    localStorage.removeItem(key2);
  }
}
function forgetAll() {
  limits = void 0;
  forget(() => true);
}
document.addEventListener("visibilitychange", () => document.visibilityState === "hidden" && write());

// src/store.ts
var Store = class {
  listeners = /* @__PURE__ */ new Set();
  listen(listener) {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  }
  changed() {
    for (const listener of this.listeners) listener();
  }
};
function useStore(store) {
  const [, draw3] = p2((count7, _3) => count7 + 1, 0);
  d2(() => store.listen(() => draw3()), [store]);
}

// src/last-project.ts
var LastProject = class extends Store {
  /** Nothing if there never was one, or if it is gone. */
  id = isPaired() ? lastOpened() : void 0;
  set(project2) {
    if (project2 === this.id) return;
    this.id = project2;
    keepLastOpened(project2);
    this.changed();
  }
  forget() {
    this.id = void 0;
    this.changed();
  }
};
var lastProject = new LastProject();

// src/centred.module.css
var page = "centred_page";
var logo = "centred_logo";
var box = "centred_box";

// src/keys.module.css
var key = "keys_key";
var go = "keys_go";
var bad2 = "keys_bad";
var small = "keys_small";
var main = "keys_main";

// src/pairing.module.css
var form = "pairing_form";
var code = "pairing_code";
var problem = "pairing_problem";

// src/pairing.tsx
function Pairing({ onPaired }) {
  const [code5, setCode] = s2("");
  const [problem9, setProblem] = s2("");
  const submit = async (event) => {
    event.preventDefault();
    setProblem("");
    try {
      if (await pair(code5)) return onPaired();
      setProblem(texts_default.pairing.wrong_code.web);
    } catch {
      setProblem(texts_default.pairing.not_reached.web);
    }
  };
  return /* @__PURE__ */ a3("main", { class: page, children: [
    /* @__PURE__ */ a3("img", { class: logo, src: "/icon-192.png", alt: "", width: "72", height: "72" }),
    /* @__PURE__ */ a3("h1", { children: "Choreographer" }),
    /* @__PURE__ */ a3("form", { class: `${box} ${form}`, onSubmit: submit, children: [
      /* @__PURE__ */ a3("label", { for: "code", children: [
        "Enter the code that ",
        /* @__PURE__ */ a3("code", { children: "choreographer web" }),
        " shows in the terminal."
      ] }),
      /* @__PURE__ */ a3(
        "input",
        {
          class: code,
          id: "code",
          value: code5,
          onInput: (event) => setCode(event.currentTarget.value),
          autocomplete: "off",
          autocapitalize: "characters",
          spellcheck: false,
          required: true
        }
      ),
      /* @__PURE__ */ a3("button", { class: go, type: "submit", children: texts_default.pairing.connect_button.web }),
      /* @__PURE__ */ a3("p", { class: `can-select ${problem} ${COLORS.bad}`, role: "alert", children: problem9 })
    ] })
  ] });
}

// src/bar.module.css
var bar = "bar_bar";
var own2 = "bar_own";
var room = "bar_room";
var layer = "bar_layer";
var ground = "bar_ground";
var rowGround = "bar_rowGround";
var parts = "bar_parts";
var back = "bar_back";
var logo2 = "bar_logo";
var names = "bar_names";
var switching = "bar_switching";
var dot = "bar_dot";
var title = "bar_title";
var state = "bar_state";
var buttons = "bar_buttons";
var row = "bar_row";
var problem2 = "bar_problem";
var notice = "bar_notice";
var withRow = "bar_withRow";
var shared = "bar_shared";

// src/disc.module.css
var disc = "disc_disc";
var small2 = "disc_small";
var good2 = "disc_good";
var bad3 = "disc_bad";
var working2 = "disc_working";
var you2 = "disc_you";
var rest2 = "disc_rest";
var hold2 = "disc_hold";

// src/disc.tsx
var COLORS2 = {
  good: good2,
  bad: bad3,
  working: working2,
  you: you2,
  rest: rest2,
  hold: hold2
};
function Disc({ icon: icon2, isSmall }) {
  const [look, Drawing] = SIGNS[icon2];
  return /* @__PURE__ */ a3("span", { class: `${disc} ${isSmall ? small2 : ""} ${COLORS2[look]}`, "aria-hidden": "true", children: !isSmall && /* @__PURE__ */ a3(Drawing, {}) });
}

// src/notice.module.css
var notice2 = "notice_notice";
var bad4 = "notice_bad";

// src/notice.tsx
function Problem({ children, role, isWarning }) {
  return /* @__PURE__ */ a3("div", { class: `${notice2} ${isWarning ? "" : bad4}`, role, children: [
    /* @__PURE__ */ a3(Disc, { icon: isWarning ? "warning" : "failed" }),
    /* @__PURE__ */ a3("div", { class: "can-select", children })
  ] });
}
function Notice({ status: [kind3, text15] }) {
  const isShown = kind3 === "bad" || kind3 === "warning";
  return (
    // Always there, so that screen readers notice a change.
    /* @__PURE__ */ a3("div", { role: "status", children: isShown && /* @__PURE__ */ a3("p", { class: `${notice2} ${kind3 === "bad" ? bad4 : ""}`, children: [
      /* @__PURE__ */ a3(Disc, { icon: kind3 === "bad" ? "failed" : "warning" }),
      /* @__PURE__ */ a3("span", { class: "can-select", children: text15 })
    ] }) })
  );
}

// src/run-button.module.css
var button = "run_button_button";

// src/sending.ts
var SHORTEST = 600;
var PATIENCE_FOR_CHANGES = 3e4;
var sleep = (time4) => new Promise((resolve) => setTimeout(resolve, time4));
async function carryOut(request2, noAnswer) {
  const patience = request2.type === "request_changes" ? PATIENCE_FOR_CHANGES : void 0;
  const release4 = hold();
  try {
    const [answer3] = await Promise.all([send(request2, { patience }), sleep(SHORTEST)]);
    return problemIn(answer3)?.[1];
  } catch {
    return noAnswer;
  } finally {
    release4();
  }
}

// src/run-button.tsx
var PAUSE2 = {
  request: "pause_project",
  name: texts_default.run_button.pause.web,
  running: texts_default.run_button.pausing.web,
  Icon: PauseIcon
};
var RESUME = {
  request: "resume_project",
  name: texts_default.run_button.resume.web,
  running: texts_default.run_button.resuming.web,
  Icon: GoOnIcon
};
var START = {
  request: "resume_project",
  name: texts_default.run_button.start.web,
  running: texts_default.run_button.starting.web,
  Icon: GoOnIcon
};
var ACTIONS = {
  active: PAUSE2,
  draining: PAUSE2,
  idle: PAUSE2,
  paused: RESUME,
  stopped: START
};
var NO_ANSWER = texts_default.run_button.no_answer.web;
var LONGEST = 3e3;
var sleep2 = (time4) => new Promise((resolve) => setTimeout(resolve, time4));
function useRun(project2, isCurrent) {
  const [pressed, setPressed] = s2();
  const [failure, setFailure] = s2();
  const problem9 = failure && failure.project === project2?.id ? failure.text : "";
  const isWaiting = pressed && pressed.project === project2?.id && !(pressed.isDone && pressed.from !== project2?.state);
  const action = isWaiting ? pressed.action : ACTIONS[project2?.state ?? "idle"];
  const press = async () => {
    if (isWaiting || !project2) return;
    const { id, state: from } = project2;
    setFailure(void 0);
    setPressed({ project: id, action, from, isDone: false });
    const request2 = { type: action.request, project: id };
    const failed9 = await carryOut(request2, NO_ANSWER);
    if (failed9 !== void 0) {
      setFailure({ project: id, text: failed9 });
      return setPressed(void 0);
    }
    const done2 = { project: id, action, from, isDone: true };
    setPressed(done2);
    await sleep2(LONGEST);
    setPressed((now2) => now2 === done2 ? void 0 : now2);
  };
  const running2 = isWaiting ? action.running : "";
  return { action, running: running2, problem: problem9, canPress: isCurrent && !isWaiting, press };
}
function RunButton({ run: { action, canPress, press } }) {
  return /* @__PURE__ */ a3(
    "button",
    {
      class: `${small} ${action === START ? main : ""} ${button}`,
      type: "button",
      "aria-label": action.name,
      title: action.name,
      onClick: press,
      disabled: !canPress,
      children: /* @__PURE__ */ a3(action.Icon, {})
    }
  );
}

// src/bar.tsx
function Bar(props) {
  const { bar: bar6, title: title12, canSelect, state: state9, stateColor = COLORS.quiet, status: status2, onSwitch, hasLogo, back: back2, own: own4, runs, limits: limits2, children } = props;
  const run = useRun(runs, status2[0] === "good");
  const [color, words2] = run.running ? [COLORS.quiet, run.running] : status2[0] === "quiet" ? [COLORS.quiet, status2[1]] : [stateColor, state9];
  const line9 = /* @__PURE__ */ a3("span", { class: `${state} ${color}`, children: words2 });
  return /* @__PURE__ */ a3("header", { ref: bar6, class: `${bar} ${ground} ${props.isShared ? shared : own2}`, children: [
    /* @__PURE__ */ a3("div", { class: `${parts} ${children ? withRow : ""}`, children: [
      hasLogo && /* @__PURE__ */ a3("img", { class: logo2, src: "/icon-192.png", alt: "", width: "40", height: "40" }),
      back2 && /* @__PURE__ */ a3("button", { class: back, type: "button", "aria-label": back2.label, onClick: back2.onBack, children: /* @__PURE__ */ a3(BackIcon, {}) }),
      onSwitch ? /* @__PURE__ */ a3("h1", { class: switching, children: /* @__PURE__ */ a3(
        "button",
        {
          class: names,
          type: "button",
          "aria-haspopup": "dialog",
          "aria-label": `Switch the project: ${title12}, ${words2}`,
          onClick: onSwitch,
          children: [
            !hasLogo && /* @__PURE__ */ a3("span", { class: `${dot} ${stateColor}`, "aria-hidden": "true" }),
            /* @__PURE__ */ a3("span", { class: title, children: [
              /* @__PURE__ */ a3("span", { children: title12 }),
              /* @__PURE__ */ a3(ChooseIcon, {})
            ] }),
            line9
          ]
        }
      ) }) : /* @__PURE__ */ a3("div", { class: `${names} ${canSelect ? "can-select" : ""}`, children: [
        /* @__PURE__ */ a3("h1", { class: title, children: title12 }),
        line9
      ] }),
      /* @__PURE__ */ a3("div", { class: buttons, children: [
        own4 && /* @__PURE__ */ a3(
          "button",
          {
            class: `${small} ${button}`,
            type: "button",
            "aria-label": own4.label,
            title: own4.label,
            disabled: own4.isDisabled,
            onMouseDown: (event) => event.preventDefault(),
            onClick: own4.onPress,
            children: /* @__PURE__ */ a3(own4.Icon, {})
          }
        ),
        runs && /* @__PURE__ */ a3(RunButton, { run }),
        limits2
      ] }),
      children && /* @__PURE__ */ a3("div", { class: row, children })
    ] }),
    /* @__PURE__ */ a3("p", { class: `can-select ${problem2} ${COLORS.bad}`, role: "alert", children: run.problem }),
    /* @__PURE__ */ a3("div", { class: notice, children: /* @__PURE__ */ a3(Notice, { status: status2 }) })
  ] });
}
function BarRow({ bar: bar6, hasOwnGround, children }) {
  return /* @__PURE__ */ a3("header", { ref: bar6, class: `${bar} ${room} ${hasOwnGround ? "" : rowGround}`, children: children && /* @__PURE__ */ a3("div", { class: row, children }) });
}

// src/keyboard.ts
var SMALLEST = 120;
function watchView(view, onChange) {
  let full2 = { width: view.width, height: view.height };
  const update = () => {
    if (view.width !== full2.width || view.height > full2.height) {
      full2 = { width: view.width, height: view.height };
    }
    onChange(view.height < full2.height - SMALLEST);
  };
  update();
  view.addEventListener("resize", update);
  view.addEventListener("scroll", update);
  return () => {
    view.removeEventListener("resize", update);
    view.removeEventListener("scroll", update);
  };
}
var TEXT_FIELDS2 = "textarea, input:not([type=radio], [type=checkbox])";
function useIsKeyboardOpen() {
  const [isOpen2, setOpen] = s2(false);
  y2(() => {
    const view = window.visualViewport;
    if (!view) return;
    let full2 = { width: view.width, height: view.height };
    const update = (event) => {
      const isWriting2 = !!document.activeElement?.matches(TEXT_FIELDS2);
      const isResized = event?.type === "resize" && !isWriting2;
      if (isResized || view.width !== full2.width || view.height > full2.height) {
        full2 = { width: view.width, height: view.height };
      }
      setOpen(isWriting2 && view.height < full2.height - SMALLEST);
    };
    const onFocus = () => setTimeout(update);
    view.addEventListener("resize", update);
    document.addEventListener("focusin", onFocus);
    document.addEventListener("focusout", onFocus);
    return () => {
      view.removeEventListener("resize", update);
      document.removeEventListener("focusin", onFocus);
      document.removeEventListener("focusout", onFocus);
    };
  }, []);
  return isOpen2;
}
function useKeyboard(ref) {
  y2(() => {
    const view = window.visualViewport;
    if (!view) return;
    let wasOpen = false;
    return watchView(view, (isOpen2) => {
      const element = ref.current;
      if (!element) return;
      const covered = document.documentElement.clientHeight - view.height;
      const { style } = element;
      if (covered < SMALLEST || view.scale > 1.05) {
        for (const name8 of ["top", "bottom", "height", "--safe-bottom"]) style.removeProperty(name8);
      } else {
        style.setProperty("top", `${view.offsetTop + 4}px`);
        style.setProperty("bottom", "auto");
        style.setProperty("height", `${view.height - 4}px`);
        style.setProperty("--safe-bottom", "0px");
      }
      const { activeElement } = document;
      if (isOpen2 && !wasOpen && element.contains(activeElement)) {
        activeElement?.scrollIntoView({ block: "nearest" });
      }
      wasOpen = isOpen2;
    });
  }, []);
}

// src/headings.module.css
var title2 = "headings_title";
var part = "headings_part";
var section = "headings_section";
var item = "headings_item";
var label = "headings_label";
var row2 = "headings_row";

// src/limits.module.css
var button2 = "limits_button";
var short = "limits_short";
var limit = "limits_limit";
var left3 = "limits_left";
var bar2 = "limits_bar";
var reset = "limits_reset";
var report = "limits_report";

// src/tree.ts
var { compare } = new Intl.Collator("en", { numeric: true });
var byName = (one, other2) => compare(one.name, other2.name);
var newFolder = (path3, name8) => ({ path: path3, name: name8, folders: /* @__PURE__ */ new Map(), files: [], isSorted: false });
var parentOf = (path3) => path3.slice(0, Math.max(0, path3.lastIndexOf("/")));
function treeOf(files4) {
  const root = newFolder("", "");
  let last2 = root;
  for (const { path: path3, shown = path3, kind: kind3 = "file" } of files4) {
    const parent = parentOf(path3);
    if (last2.path !== parent) last2 = folderAt(root, parent, parentOf(shown));
    last2.files.push({ path: path3, name: shown.slice(shown.lastIndexOf("/") + 1), kind: kind3 });
  }
  return root;
}
function folderAt(root, path3, shown) {
  if (path3 === "") return root;
  const names4 = shown.split("/");
  let folder3 = root;
  for (const [index, part6] of path3.split("/").entries()) {
    let next3 = folder3.folders.get(part6);
    if (!next3) {
      next3 = newFolder(folder3 === root ? part6 : `${folder3.path}/${part6}`, names4[index] ?? part6);
      folder3.folders.set(part6, next3);
    }
    folder3 = next3;
  }
  return folder3;
}
function sort(folder3) {
  if (folder3.isSorted) return;
  folder3.isSorted = true;
  folder3.files.sort(byName);
  folder3.folders = new Map([...folder3.folders].sort(([, one], [, other2]) => byName(one, other2)));
}
function rowOf(folder3) {
  const all7 = [folder3];
  for (let last2 = folder3; last2.files.length === 0 && last2.folders.size === 1; ) {
    [last2] = [...last2.folders.values()];
    all7.push(last2);
  }
  return all7;
}
function rowsOf(root, open9) {
  const rows5 = [];
  const add3 = (folder3, level) => {
    sort(folder3);
    const count7 = folder3.folders.size + folder3.files.length;
    let position = 0;
    let before4 = "";
    const row13 = (path3, name8, kind3, isOpen2) => {
      position += 1;
      const key2 = path3 === before4 ? `${path3}\0${position}` : path3;
      before4 = path3;
      rows5.push({ key: key2, path: path3, parent: folder3.path, name: name8, level, position, count: count7, kind: kind3, isOpen: isOpen2 });
    };
    for (const one of folder3.folders.values()) {
      const all7 = rowOf(one);
      const last2 = all7.at(-1);
      const isOpen2 = open9.has(last2.path);
      row13(last2.path, all7.map(({ name: name8 }) => name8).join("/"), "folder", isOpen2);
      if (isOpen2) add3(last2, level + 1);
    }
    for (const { path: path3, name: name8, kind: kind3 } of folder3.files) row13(path3, name8, kind3, false);
  };
  add3(root, 1);
  return rows5;
}
function toggle(open9, { path: path3, parent, isOpen: isOpen2 }) {
  const now2 = new Set(open9);
  for (let one = path3; one !== parent && one !== ""; one = parentOf(one)) {
    if (isOpen2) now2.delete(one);
    else now2.add(one);
  }
  return now2;
}
function unfold(root, open9, path3) {
  if (path3 === "") return void 0;
  const now2 = new Set(open9);
  let folder3 = root;
  for (const part6 of path3.split("/")) {
    const next3 = folder3.folders.get(part6);
    if (!next3) return void 0;
    now2.add(next3.path);
    folder3 = next3;
  }
  for (const { path: path4 } of rowOf(folder3)) now2.add(path4);
  return now2.size === open9.size ? void 0 : now2;
}
var NONE = /* @__PURE__ */ new Set();
var rowsIn = (folder3) => rowsOf(folder3, NONE);
function columnsOf(root, folder3, file3) {
  const goal = file3 === void 0 ? folder3 ?? "" : parentOf(file3);
  let last2 = { folder: root, name: "", selected: void 0 };
  const columns3 = [last2];
  while (last2.folder.path === "" ? goal !== "" : goal.startsWith(`${last2.folder.path}/`)) {
    const rest5 = last2.folder.path === "" ? goal : goal.slice(last2.folder.path.length + 1);
    const next3 = last2.folder.folders.get(rest5.split("/", 1)[0]);
    if (!next3) break;
    const all7 = rowOf(next3);
    const end3 = all7.at(-1);
    last2.selected = end3.path;
    last2 = { folder: end3, name: all7.map(({ name: name8 }) => name8).join("/"), selected: void 0 };
    columns3.push(last2);
  }
  last2.selected = file3;
  return columns3;
}

// src/history.ts
function keyIn(text15) {
  return text15 && /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(text15) ? text15 : void 0;
}
function seenIn(text15) {
  return text15 && /^[0-9a-f]{64}\.(png|jpg|gif|webp)$/.test(text15) ? text15 : void 0;
}
var encode = (path3) => encodeURIComponent(path3).replaceAll("%2F", "/");
function placeIn({ isInbox, isPlanner, isIdeas, idea, isFiles, folder: folder3, file: file3, line: line9, lastLine, isFromReview }) {
  if (isInbox) return "&inbox";
  if (isPlanner) return "&planner";
  if (isIdeas) return idea === void 0 ? "&ideas" : `&idea=${idea}`;
  if (!isFiles) return "";
  if (file3) {
    const lines5 = line9 === void 0 ? "" : `&line=${line9}${lastLine === void 0 ? "" : `-${lastLine}`}`;
    return `&file=${encode(file3)}${lines5}${isFromReview ? "&from=review" : ""}`;
  }
  return folder3 ? `&files=${encode(folder3)}` : "&files";
}
function addressOf(route) {
  const { seen: seen2 } = route;
  const below2 = addressBelow(route);
  return below2.startsWith("#project=") && seen2 !== void 0 ? `${below2}&seen=${seen2}` : below2;
}
function addressBelow(route) {
  const { project: project2, view, question: question2, proposal, approach, review: review2, failure, task: task3, usage, projects, decisions, fresh, image: image5, picture: picture2, unsent: unsent3, part: part6 } = route;
  if (project2 === void 0) return projects ? "#projects" : location.pathname;
  const address = `#project=${project2}${placeIn(route)}${view ? `&${view}` : ""}`;
  if (image5 !== void 0) return `${address}&image=${image5}`;
  if (picture2 !== void 0) return `${address}&picture=${encode(picture2)}`;
  if (unsent3 !== void 0) return `${address}&unsent=${unsent3}`;
  if (part6) return `${address}${part6 === "draft" ? "&draft" : "&about"}`;
  if (usage) return `${address}&usage`;
  if (projects) return `${address}&projects`;
  if (decisions) return `${address}&decisions`;
  if (fresh) return `${address}&fresh`;
  if (proposal !== void 0) return `${address}&proposal=${proposal}`;
  if (review2 !== void 0) return `${address}&review=${review2}`;
  if (failure !== void 0) return `${address}&failure=${failure}`;
  if (task3 !== void 0) return `${address}&task=${task3}`;
  if (approach) return `${address}&work=${approach.work}&approach=${approach.version}`;
  if (!question2) return route.isInbox ? location.pathname : address;
  const work2 = question2.work === null ? "" : `&work=${question2.work}`;
  return `${address}${work2}&question=${question2.id}`;
}
function placeOf(parts3) {
  if (parts3.has("inbox")) return { isInbox: true };
  if (parts3.has("planner")) return { isPlanner: true };
  const idea = parts3.get("idea");
  if (idea === "new") return { isIdeas: true, idea };
  if (idea !== null && /^\d{1,15}$/.test(idea)) return { isIdeas: true, idea: Number(idea) };
  if (idea !== null || parts3.has("ideas")) return { isIdeas: true };
  const file3 = parts3.get("file");
  if (file3) {
    const [, line9, lastLine] = /^([1-9]\d{0,6})(?:-(\d{1,7}))?$/.exec(parts3.get("line") ?? "") ?? [];
    return {
      isFiles: true,
      file: file3,
      ...line9 && { line: Number(line9) },
      ...Number(lastLine) > Number(line9) && { lastLine: Number(lastLine) },
      ...parts3.get("from") === "review" && { isFromReview: true }
    };
  }
  if (!parts3.has("files") && file3 === null) return {};
  const folder3 = parts3.get("files");
  return folder3 ? { isFiles: true, folder: folder3 } : { isFiles: true };
}
function filesPlaceOf({ folder: folder3, file: file3, line: line9, lastLine, isFromReview }) {
  return { folder: folder3, file: file3, line: line9, lastLine, isFromReview };
}
function routeOf(hash) {
  const parts3 = new URLSearchParams(hash);
  const route = routeBelow(parts3);
  const seen2 = seenIn(parts3.get("seen"));
  return route.project !== void 0 && seen2 ? { ...route, seen: seen2 } : route;
}
function routeBelow(parts3) {
  const number5 = (name8) => {
    const text15 = parts3.get(name8) ?? "";
    return /^\d{1,15}$/.test(text15) ? Number(text15) : void 0;
  };
  const project2 = number5("project");
  if (project2 === void 0) return parts3.has("projects") ? { projects: true } : {};
  const view = parts3.has("board") ? "board" : parts3.has("graph") ? "graph" : void 0;
  const place9 = { project: project2, ...placeOf(parts3), view };
  const image5 = number5("image");
  if (image5 !== void 0) return { ...place9, image: image5 };
  const picture2 = parts3.get("picture");
  if (picture2 && place9.isFiles) return { ...place9, picture: picture2 };
  const unsent3 = keyIn(parts3.get("unsent"));
  if (unsent3 !== void 0) return { ...place9, unsent: unsent3 };
  const isIdea = typeof place9.idea === "number";
  if (isIdea && parts3.has("about")) return { ...place9, part: "all" };
  if (isIdea && parts3.has("draft")) return { ...place9, part: "draft" };
  if (parts3.has("usage")) return { ...place9, usage: true };
  if (parts3.has("projects")) return { ...place9, projects: true };
  if (parts3.has("decisions")) return { ...place9, decisions: true };
  if (parts3.has("fresh") && place9.isPlanner) return { ...place9, fresh: true };
  const work2 = number5("work");
  const proposal = number5("proposal");
  if (proposal !== void 0) return { ...place9, proposal };
  const review2 = number5("review");
  if (review2 !== void 0) return { ...place9, review: review2 };
  const failure = number5("failure");
  if (failure !== void 0) return { ...place9, failure };
  const task3 = number5("task");
  if (task3 !== void 0) return { ...place9, task: task3 };
  const version2 = number5("approach");
  if (version2 !== void 0 && work2 !== void 0) return { ...place9, approach: { work: work2, version: version2 } };
  const id = number5("question");
  if (id === void 0) return place9;
  if (parts3.has("work") && work2 === void 0) return place9;
  if (place9.isIdeas && (!isIdea || work2 !== void 0)) return place9;
  return { ...place9, question: { work: work2 ?? null, id } };
}
function sheetOf(project2, { about: about9 }) {
  switch (about9?.type) {
    case "question":
      return { project: project2, question: { work: about9.work, id: about9.id } };
    case "proposal":
      return { project: project2, proposal: about9.id };
    case "approach":
      return { project: project2, approach: { work: about9.id, version: about9.version } };
    case "review":
      return { project: project2, review: about9.id };
    case "work":
      return { project: project2, failure: about9.id };
    case "idea":
      return { project: project2, isIdeas: true, idea: about9.id, part: about9.has_draft ? "draft" : void 0 };
    default:
      return void 0;
  }
}
function inInbox(route) {
  const { project: project2, isPlanner, isIdeas, isFiles } = route;
  return project2 === void 0 || isPlanner || isIdeas || isFiles ? route : { ...route, isInbox: true };
}
var isItem = ({ question: question2, proposal, approach, review: review2, failure }) => !!question2 || proposal !== void 0 || !!approach || review2 !== void 0 || failure !== void 0;
function entriesFromInbox(route) {
  const entries = entriesOf(inInbox(route));
  if (typeof route.idea !== "number") return entries;
  return [addressOf({}), ...entries.slice(route.part ? 3 : 2)];
}
function entriesOf(route) {
  const { project: project2, isInbox, isPlanner, isIdeas, idea, isFiles, folder: folder3, file: file3, view } = route;
  const entries = [addressOf({})];
  if (project2 === void 0 || isInbox) {
  } else if (isPlanner) entries.push(addressOf({ project: project2, isPlanner, view }));
  else if (isIdeas) {
    entries.push(addressOf({ project: project2, isIdeas, view }));
    if (idea !== void 0) entries.push(addressOf({ project: project2, isIdeas, idea, view }));
  } else if (isFiles) {
    entries.push(addressOf({ project: project2, isFiles, folder: file3 ? parentOf(file3) : folder3, view }));
    if (file3) entries.push(addressOf({ project: project2, isFiles, ...filesPlaceOf(route), view }));
  } else {
    entries.push(addressOf({ project: project2 }));
    if (view) entries.push(addressOf({ project: project2, view }));
  }
  for (const own4 of [addressBelow(route), addressOf(route)]) {
    if (entries.at(-1) !== own4) entries.push(own4);
  }
  return entries;
}
function wayTo(from, to) {
  let same = 0;
  while (same < from.length && same < to.length && from[same] === to[same]) same += 1;
  const isOver2 = same < from.length && same < to.length;
  return {
    back: from.length - same - (isOver2 ? 1 : 0),
    over: isOver2 ? to[same] : void 0,
    below: to.slice(isOver2 ? same + 1 : same)
  };
}

// src/route.ts
var CHANGED = "route-changed";
var current = () => routeOf(location.hash.slice(1));
var isInPlace = true;
var isGoingBack = false;
var hasGoneBack = () => {
};
var next;
var isListening = false;
function mayMove() {
  return !isInPlace;
}
function addAbove() {
  const route = current();
  const { project: project2, isInbox, projects } = route;
  if (history.state || project2 === void 0 && !projects) return;
  if (isInbox && project2 !== void 0) lastProject.set(project2);
  const isForInbox = isInbox || isItem(route) || typeof route.idea === "number";
  const entries = isForInbox ? entriesFromInbox(route) : entriesOf(route);
  history.replaceState(null, "", entries[0]);
  addBelow(entries, 1);
}
function addBelow(entries, from) {
  for (let index = from; index < entries.length; index += 1) {
    const state9 = { isFromAbove: true, above: entries.slice(0, index) };
    history.pushState(state9, "", entries[index]);
  }
}
addAbove();
function useRoute() {
  const [route, setRoute] = s2(current);
  y2(() => {
    const update = (event) => {
      isInPlace = event instanceof PopStateEvent && event.hasUAVisualTransition;
      isGoingBack = false;
      hasGoneBack();
      setRoute(current());
      goToNext();
    };
    addEventListener("popstate", update);
    addEventListener(CHANGED, update);
    isListening = true;
    goToNext();
    return () => {
      isListening = false;
      removeEventListener("popstate", update);
      removeEventListener(CHANGED, update);
    };
  }, []);
  return route;
}
function goToNext() {
  const after2 = next;
  next = void 0;
  if (after2) goBeside(after2.route, after2.entries);
}
var entry = () => history.state;
function entriesNow() {
  const own4 = addressOf(current());
  if (!entry()?.isFromAbove) return [own4];
  const above5 = entry()?.above;
  return above5 ? [...above5, own4] : entriesOf(current());
}
var routesAbove = () => (entry()?.above ?? []).map((address) => routeOf(address.split("#")[1] ?? ""));
function cameFrom() {
  const above5 = routesAbove().at(-1);
  if (above5?.review !== void 0) return "review";
  return above5?.idea !== void 0 ? "idea" : above5?.isPlanner && "planner";
}
var isFromInbox = () => entry()?.above?.at(-1) === addressOf({});
var reviewAbove = () => routesAbove().find(({ review: review2 }) => review2 !== void 0)?.review;
var openings = 0;
function goTo(route) {
  const isOther = route.isPlanner || route.isIdeas || route.isFiles;
  const place9 = isOther ? { ...route, view: current().view ?? route.view } : route;
  if (route.file !== void 0 && !current().isFiles) openings += 1;
  history.pushState({ isFromAbove: true, above: entriesNow() }, "", addressOf(place9));
  dispatchEvent(new Event(CHANGED));
}
function goAside(route) {
  if (isGoingBack) return;
  history.pushState({ isFromAbove: true, above: entriesNow() }, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}
function goOver(route) {
  const { isInbox, view } = current();
  const place9 = isInbox && isItem(route) ? { ...route, isInbox, view } : route;
  history.replaceState(history.state, "", addressOf(place9));
  dispatchEvent(new Event(CHANGED));
}
function goUpTo(route) {
  if (history.state?.isFromAbove) {
    if (isGoingBack) return;
    isGoingBack = true;
    hasGoneBack = hold();
    history.back();
    return;
  }
  history.replaceState(null, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}
function goBeside(route, entries = entriesOf(route)) {
  if (isGoingBack || !isListening) {
    next = { route, entries };
    return;
  }
  const from = current();
  if (addressOf(route) === addressOf(from)) return;
  const { back: back2, over, below: below2 } = wayTo(entriesNow(), entries);
  if (back2 > 0) {
    isGoingBack = true;
    hasGoneBack = hold();
    next = { route, entries };
    history.go(-back2);
    return;
  }
  if (over !== void 0) history.replaceState(history.state, "", over);
  addBelow(entries, entries.length - below2.length);
  dispatchEvent(new Event(CHANGED));
}

// src/links.tsx
function PageLink({ to, class: name8, isBeside, isCurrent, label: label3, onOpen, children }) {
  const open9 = (event) => {
    event.preventDefault();
    onOpen?.();
    (isBeside ? goBeside : goTo)(to);
  };
  return /* @__PURE__ */ a3("a", { class: name8, href: addressOf(to), "aria-current": isCurrent ? "page" : void 0, "aria-label": label3, onClick: open9, children });
}

// src/finger.ts
var SLOP = 4;
var MOMENT = 80;
function follow(element, follower) {
  const { axis: axis2, isOurs, onBegin, onMove, onEnd, onCancel } = follower;
  let from;
  let start2;
  let last2 = [];
  const placeOf5 = (point) => axis2 === "x" ? point.clientX : point.clientY;
  const move = (point, time4) => {
    if (!from) return false;
    const place9 = placeOf5(point);
    if (start2 === void 0) {
      const x3 = point.clientX - from.point.clientX;
      const y3 = point.clientY - from.point.clientY;
      const [way, other2] = axis2 === "x" ? [x3, y3] : [y3, x3];
      if (Math.max(Math.abs(way), Math.abs(other2)) < SLOP) return false;
      if (Math.abs(way) <= Math.abs(other2) || !isOurs(from.target, way, from.isMouse, from.point)) {
        from = void 0;
        return false;
      }
      start2 = place9;
      onBegin();
    }
    last2 = [...last2.filter((one) => time4 - one.time < MOMENT), { time: time4, place: place9 }];
    onMove(place9 - start2);
    return true;
  };
  const end3 = (time4) => {
    const began = start2;
    from = start2 = void 0;
    const newest3 = last2.at(-1);
    const oldest = last2.find((one) => time4 !== void 0 && time4 - one.time < MOMENT);
    last2 = [];
    if (began === void 0 || !newest3) return;
    if (time4 === void 0) return onCancel();
    const speed = oldest && time4 > oldest.time ? (newest3.place - oldest.place) / (time4 - oldest.time) : 0;
    onEnd(newest3.place - began, speed);
  };
  const onTouchStart = (event) => {
    const touch = event.touches[0];
    if (event.touches.length !== 1 || !touch) return end3();
    const target = event.target;
    from = { target, point: touch, isMouse: false };
    const over = (event2) => {
      target.removeEventListener("touchend", over);
      target.removeEventListener("touchcancel", over);
      end3(event2.type === "touchend" ? event2.timeStamp : void 0);
    };
    target.addEventListener("touchend", over);
    target.addEventListener("touchcancel", over);
  };
  const onTouchMove = (event) => {
    const touch = event.touches[0];
    if (touch && move(touch, event.timeStamp) && event.cancelable) event.preventDefault();
  };
  const onMouseMove = (event) => void move(event, event.timeStamp);
  const onMouseUp = (event) => {
    removeEventListener("pointermove", onMouseMove);
    removeEventListener("pointerup", onMouseUp);
    end3(event.timeStamp);
  };
  const onMouseDown = (event) => {
    if (event.pointerType !== "mouse" || event.button !== 0) return;
    from = { target: event.target, point: event, isMouse: true };
    addEventListener("pointermove", onMouseMove);
    addEventListener("pointerup", onMouseUp);
  };
  element.addEventListener("touchstart", onTouchStart, { passive: true });
  element.addEventListener("touchmove", onTouchMove, { passive: false });
  element.addEventListener("pointerdown", onMouseDown);
  return () => {
    element.removeEventListener("touchstart", onTouchStart);
    element.removeEventListener("touchmove", onTouchMove);
    element.removeEventListener("pointerdown", onMouseDown);
    removeEventListener("pointermove", onMouseMove);
    removeEventListener("pointerup", onMouseUp);
  };
}

// src/motion.ts
var PULL = 0.035;
var FRAME = 1e3 / 60;
var LONGEST2 = 1500;
var SMALLEST2 = 5e-4;
var EASE = "cubic-bezier(0.22, 0.9, 0.24, 1)";
var isCalm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
var Movement = class {
  constructor(parts3, at5, end3 = 1, give3 = 0) {
    this.parts = parts3;
    this.at = at5;
    this.end = end3;
    this.give = give3;
    this.put(at5);
  }
  parts;
  at;
  end;
  give;
  running;
  /** Also while it moves. The speed is for one millisecond. */
  now() {
    if (!this.running) return { at: this.at, speed: 0 };
    const { animations, path: path3 } = this.running;
    const { at: at5, speed } = path3(Number(animations[0]?.currentTime ?? 0));
    return { at: this.limit(at5), speed };
  }
  /** Puts it somewhere at once, such as below the finger. */
  put(at5) {
    this.running?.stop();
    this.at = this.limit(at5);
    for (const [element, look] of this.parts) Object.assign(element.style, look(this.at));
  }
  /**
   * Lets it move on to `goal` with the speed that it has, or that the finger had. A goal beyond the
   * end makes it leave without slowing down there. Returns whether it arrived: something else can
   * take it over on the way.
   */
  to(goal, speed = this.now().speed) {
    const from = this.now().at;
    const end3 = this.limit(goal);
    this.put(end3);
    if (from === end3 || isCalm()) {
      return Promise.resolve(true);
    }
    const path3 = spring(from, speed, goal);
    const places2 = [from];
    for (let time4 = FRAME; time4 < LONGEST2; time4 += FRAME) {
      const at5 = this.limit(path3(time4).at);
      const left5 = (end3 - at5) * Math.sign(end3 - from);
      if (left5 < SMALLEST2) break;
      places2.push(at5);
    }
    places2.push(end3);
    const duration = (places2.length - 1) * FRAME;
    const animations = this.parts.map(
      ([element, look]) => element.animate(places2.map((at5) => look(at5)), duration)
    );
    const release4 = hold();
    return new Promise((resolve) => {
      const finish = (hasArrived) => {
        if (this.running !== running2) return;
        this.running = void 0;
        release4();
        for (const animation of animations) animation.cancel();
        resolve(hasArrived);
      };
      const running2 = { animations, path: path3, stop: () => finish(false) };
      this.running = running2;
      for (const animation of animations) animation.finished.catch(() => {
      });
      animations[0]?.finished.then(() => finish(true), () => {
      });
    });
  }
  limit(at5) {
    return Math.min(this.end + this.give, Math.max(-this.give, at5));
  }
};
function spring(from, speed, goal) {
  const way = from - goal;
  const push2 = speed + PULL * way;
  return (time4) => {
    const rest5 = Math.exp(-PULL * time4);
    const left5 = way + push2 * time4;
    return { at: goal + left5 * rest5, speed: (push2 - PULL * left5) * rest5 };
  };
}

// src/sheet.module.css
var place = "sheet_place";
var leaving = "sheet_leaving";
var shade = "sheet_shade";
var sheet = "sheet_sheet";
var above = "sheet_above";
var head = "sheet_head";
var name = "sheet_name";
var close = "sheet_close";
var notice3 = "sheet_notice";
var content = "sheet_content";
var top = "sheet_top";
var filled = "sheet_filled";
var actions = "sheet_actions";

// src/sheet.tsx
function useSheet(route, above5, status2) {
  const isOpen2 = addressOf(route) !== addressOf(above5);
  const [last2, setLast] = s2();
  const canLeave = _2(false);
  d2(() => {
    canLeave.current = isOpen2;
    if (isOpen2) setLast(route);
  }, [route]);
  const onLeave = () => {
    if (!canLeave.current) return;
    canLeave.current = false;
    goUpTo(above5);
  };
  const onGone = () => setLast(void 0);
  return [isOpen2 ? route : last2, { isOpen: isOpen2, onLeave, onGone, status: status2 }];
}
var isReplaced = false;
var FLICK = 0.5;
var SHORTEST2 = 16;
var FAR = 1 / 3;
var GONE = 1.15;
function closes(way, speed, height) {
  if (Math.abs(speed) > FLICK) return speed > 0 && way > SHORTEST2;
  return way > height * FAR;
}
var FIELDS = 'textarea, input:not([type="radio"], [type="checkbox"])';
function isFree(from, sheet2) {
  const { activeElement } = document;
  if (activeElement?.matches(FIELDS) && sheet2.contains(activeElement)) return false;
  if (getSelection()?.isCollapsed === false) return false;
  if (sheet2.querySelector("[data-reading]")) return false;
  for (let one = from; one && one !== sheet2; one = one.parentElement) {
    if (one.scrollTop > 0) return false;
  }
  return true;
}
function Sheet({ frame: frame2, icon: icon2, name: name8, actions: actions2, top: top5, isFilled, isPlaceKept, content: given, children }) {
  const { isOpen: isOpen2, onLeave, onGone, status: status2 } = frame2;
  const dialog = _2(null);
  const shade2 = _2(null);
  const sheet2 = _2(null);
  const head6 = _2(null);
  const own4 = _2(null);
  const content6 = given ?? own4;
  const address = _2(location.hash);
  if (isOpen2) address.current = location.hash;
  useKeptScroll(content6, `sheet ${address.current}`, () => !isPlaceKept || isOpen2, isPlaceKept);
  const movement = _2(void 0);
  useKeyboard(sheet2);
  const scrolled = _2(void 0);
  d2(() => {
    const element = dialog.current;
    if (isOpen2) {
      if (!element.open) {
        element.showModal();
        if (scrolled.current !== void 0) content6.current.scrollTop = scrolled.current;
      }
      movement.current ??= new Movement([
        [sheet2.current, (at5) => ({ transform: at5 === 0 ? "none" : `translateY(${at5 * 100}%)` })],
        [shade2.current, (at5) => ({ opacity: `${1 - at5}` })]
      ], mayMove() && !isReplaced ? 1 : 0);
      void movement.current.to(0);
      return;
    }
    scrolled.current = content6.current.scrollTop;
    element.close();
    if (!mayMove()) return onGone();
    void movement.current.to(GONE).then((hasArrived) => hasArrived && onGone());
  }, [isOpen2]);
  const wasOpen = _2(isOpen2);
  wasOpen.current = isOpen2;
  d2(() => () => {
    isReplaced = wasOpen.current;
    queueMicrotask(() => isReplaced = false);
  }, []);
  const leave = _2(onLeave);
  leave.current = onLeave;
  d2(() => {
    const element = sheet2.current;
    const moving2 = movement.current;
    let from = 0;
    let height = 1;
    const stop5 = follow(element, {
      axis: "y",
      isOurs: (target, way, isMouse) => {
        if (!dialog.current.open) return false;
        if (head6.current.contains(target)) return !isMouse || !target.closest("button");
        return !isMouse && way > 0 && isFree(target, element);
      },
      onBegin: () => {
        from = moving2.now().at;
        height = element.offsetHeight;
      },
      onMove: (way) => moving2.put(from + way / height),
      onEnd: (way, speed) => {
        if (!closes(way + from * height, speed, height)) return void moving2.to(0, speed / height);
        void moving2.to(GONE, speed / height);
        leave.current();
      },
      onCancel: () => void moving2.to(0)
    });
    return () => {
      stop5();
      moving2.put(1);
    };
  }, []);
  return /* @__PURE__ */ a3(
    "dialog",
    {
      ref: dialog,
      class: `${place} ${isOpen2 ? "" : leaving}`,
      "aria-label": name8,
      inert: !isOpen2,
      onCancel: (event) => {
        event.preventDefault();
        onLeave();
      },
      onClose: (event) => !event.currentTarget.open && onLeave(),
      children: [
        /* @__PURE__ */ a3("div", { ref: shade2, class: shade, onClick: onLeave }),
        /* @__PURE__ */ a3("div", { ref: sheet2, class: sheet, children: [
          /* @__PURE__ */ a3("div", { class: above, children: [
            /* @__PURE__ */ a3("header", { ref: head6, class: head, children: [
              /* @__PURE__ */ a3("p", { class: name, children: [
                /* @__PURE__ */ a3(Disc, { icon: icon2 }),
                name8
              ] }),
              /* @__PURE__ */ a3("button", { class: `${small} ${close}`, type: "button", "aria-label": texts_default.buttons.close.web, onClick: onLeave, children: /* @__PURE__ */ a3(CrossIcon, {}) })
            ] }),
            /* @__PURE__ */ a3("div", { class: notice3, children: /* @__PURE__ */ a3(Notice, { status: status2 }) }),
            top5 && /* @__PURE__ */ a3("div", { class: top, children: top5 })
          ] }),
          /* @__PURE__ */ a3("div", { ref: content6, class: `${content} ${isFilled ? filled : ""}`, tabIndex: -1, autofocus: true, children }),
          actions2 && /* @__PURE__ */ a3("div", { class: actions, children: actions2 })
        ] })
      ]
    }
  );
}

// src/limits.tsx
var MINUTE = 6e4;
function useNow(windows) {
  const [now2, setNow] = s2(Date.now);
  y2(() => {
    const look = () => setNow(Date.now());
    const resets = windows.flatMap(({ resets_at }) => resets_at !== null && resets_at > now2 ? [resets_at] : []);
    const wait = Math.min(MINUTE, ...resets.map((at5) => at5 - Date.now()));
    const timer4 = setTimeout(look, Math.max(0, wait));
    document.addEventListener("visibilitychange", look);
    return () => {
      clearTimeout(timer4);
      document.removeEventListener("visibilitychange", look);
    };
  }, [now2, windows]);
  return now2;
}
var hasReset = ({ resets_at }, now2) => resets_at !== null && resets_at <= now2;
var kindOf = (window2, now2) => hasReset(window2, now2) ? "good" : window2.level;
var fullName = (name8) => `${name8.replace(/h$/, "-hour").replace(/d$/, "-day")} limit`;
function shortWords(window2, now2) {
  if (hasReset(window2, now2)) return "new";
  if (window2.is_reached) return "full";
  return window2.left === null ? "–" : `${window2.left}%`;
}
function spoken(window2, now2) {
  const name8 = fullName(window2.name);
  if (hasReset(window2, now2)) return `the ${name8} was reset`;
  if (window2.is_reached) return `the ${name8} is reached`;
  return window2.left === null ? `the ${name8} is in use` : `${window2.left}% left of the ${name8}`;
}
var NONE2 = [];
function LimitsButton({ windows = NONE2, place: place9, isOld }) {
  const now2 = useNow(windows);
  const label3 = windows.length > 0 ? `Usage: ${windows.map((one) => spoken(one, now2)).join(", ")}` : texts_default.buttons.usage;
  return /* @__PURE__ */ a3(PageLink, { class: `${small} ${button2} ${isOld && windows.length > 0 ? old : ""}`, to: { ...place9, usage: true }, label: label3, children: [
    windows.length === 0 && texts_default.buttons.usage,
    windows.map((one) => /* @__PURE__ */ a3("span", { class: short, children: [
      one.name,
      " ",
      /* @__PURE__ */ a3("span", { class: COLORS[kindOf(one, now2)], children: shortWords(one, now2) })
    ] }, one.name))
  ] });
}
function UsageSheet({ frame: frame2, windows, isOld, isStopped, children }) {
  return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: "usage", name: texts_default.usage.title, isPlaceKept: true, children: [
    windows && !isStopped ? /* @__PURE__ */ a3(Limits, { ...{ windows, isOld } }) : /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: isStopped ? texts_default.limits.stopped.web : texts_default.limits.not_here.web }),
    !isStopped && children
  ] });
}
function Limits({ windows, isOld }) {
  const now2 = useNow(windows);
  if (windows.length === 0) {
    return /* @__PURE__ */ a3("p", { children: texts_default.limits.unknown.web });
  }
  const reported = Math.min(...windows.map(({ reported_at }) => reported_at));
  return /* @__PURE__ */ a3("section", { class: isOld ? old : "", children: [
    windows.map((one) => /* @__PURE__ */ a3(Limit, { window: one, now: now2 }, one.name)),
    /* @__PURE__ */ a3("p", { class: report, children: [
      "Reported ",
      ageOf(now2 - reported),
      ". This is the last report from Claude, which comes while agents work. Your other programs use the same limits, so less can be left by now."
    ] })
  ] });
}
function Limit({ window: window2, now: now2 }) {
  const isNew = hasReset(window2, now2);
  const color = COLORS[kindOf(window2, now2)];
  const left5 = isNew ? 100 : window2.is_reached ? 0 : window2.left;
  return /* @__PURE__ */ a3("div", { class: limit, children: [
    /* @__PURE__ */ a3("h2", { class: item, children: fullName(window2.name) }),
    /* @__PURE__ */ a3("p", { class: `${left3} ${color}`, children: isNew ? "was reset" : window2.words }),
    left5 !== null && /* @__PURE__ */ a3("div", { class: `${bar2} ${color}`, "aria-hidden": "true", children: /* @__PURE__ */ a3("div", { style: { width: `${left5}%` } }) }),
    window2.resets_at !== null && /* @__PURE__ */ a3("p", { class: reset, children: isNew ? `It was reset ${timeOf(window2.resets_at, now2)}. The next report says what is left.` : `Resets ${timeOf(window2.resets_at, now2)}` })
  ] });
}
function timeOf(at5, now2) {
  const day2 = new Date(at5);
  const time4 = day2.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  if (day2.toDateString() === new Date(now2).toDateString()) return `at ${time4}`;
  const date = day2.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "long" });
  return `on ${date.replace(",", "")} at ${time4}`;
}
function ageOf(age2) {
  const minutes = Math.floor(age2 / MINUTE);
  if (minutes < 1) return "just now";
  if (minutes < 120) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  return hours < 48 ? `${hours} h ago` : `${Math.floor(hours / 24)} days ago`;
}

// src/header.tsx
var Header = class extends Store {
  tops = { inbox: NOTHING, project: NOTHING };
  /** The button that only the stop of the planner has. */
  planner;
  tell(source, top5) {
    this.tops[source] = top5;
    this.changed();
  }
  setPlanner(own4) {
    this.planner = own4;
    this.changed();
  }
};
var NOTHING = { title: "", state: "", status: ["quiet", ""] };
var header = new Header();
var setPlannerButton = (own4) => header.setPlanner(own4);
function useTop(source, top5) {
  const { project: project2, title: title12, state: state9, status: status2, limits: limits2, areLimitsOld } = top5;
  d2(() => header.tell(source, top5), [project2, title12, state9, ...status2, limits2, areLimitsOld]);
}
function topOf(project2, status2) {
  return {
    project: project2,
    title: project2 ? nameOf2(project2) : texts_default.projects.unknown.web,
    state: project2 ? stateOf(project2) : status2[1],
    stateColor: COLORS[project2 ? STATES[project2.state][0] : "quiet"],
    status: status2
  };
}
function SharedHeader({ source, place: place9, usageAt, isAtPlanner, isAway }) {
  const layer2 = _2(null);
  const bar6 = _2(null);
  const [, draw3] = p2((count7, _3) => count7 + 1, 0);
  useStore(header);
  d2(() => draw3(), []);
  useKeyboard(layer2);
  d2(() => {
    const places2 = layer2.current.parentElement;
    const measure = () => places2.style.setProperty("--header", `${bar6.current.offsetHeight}px`);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(bar6.current, { box: "border-box" });
    return () => observer.disconnect();
  }, []);
  const { project: project2, limits: limits2, areLimitsOld, ...words2 } = header.tops[source];
  return /* @__PURE__ */ a3("div", { ref: layer2, class: layer, "data-header": true, inert: isAway, children: /* @__PURE__ */ a3(
    Bar,
    {
      bar: bar6,
      ...words2,
      isShared: true,
      onSwitch: () => goTo({ ...place9, projects: true }),
      hasLogo: !usageAt,
      own: isAtPlanner ? header.planner : void 0,
      runs: project2,
      limits: usageAt && /* @__PURE__ */ a3(
        LimitsButton,
        {
          windows: project2?.state === "stopped" ? void 0 : limits2,
          place: usageAt,
          isOld: !!areLimitsOld
        }
      )
    }
  ) });
}

// src/pill.ts
var besides = (at5) => {
  const part6 = at5 - Math.floor(at5);
  return part6 * (1 - part6);
};
function pulled(from, before4) {
  const more5 = before4 - besides(from);
  return (at5) => besides(at5) + more5 * Math.max(0, 1 - 2 * Math.abs(at5 - from));
}
function sent(from, goal, before4) {
  const way = Math.abs(goal - from);
  const most2 = Math.min(way, Math.sqrt(way));
  return (at5) => {
    const part6 = way === 0 ? 1 : Math.min(1, Math.max(0, (at5 - from) / (goal - from)));
    return (1 - part6) * (before4 + part6 * most2);
  };
}

// src/places.module.css
var page2 = "places_page";
var places = "places_places";
var place2 = "places_place";
var inside = "places_inside";
var withoutBar = "places_withoutBar";
var bar3 = "places_bar";
var stops = "places_stops";
var stop = "places_stop";
var link = "places_link";
var sign = "places_sign";
var light = "places_light";
var working3 = "places_working";
var pill = "places_pill";
var count = "places_count";
var old2 = "places_old";

// src/pulse.ts
var LOOK = [{ opacity: 1 }, { opacity: 0.3 }, { opacity: 1 }];
var TIMING = { duration: 800, iterations: 3, easing: "ease-in-out" };
function usePulse(pulse) {
  const element = _2(null);
  const last2 = _2(pulse);
  d2(() => {
    if (last2.current === pulse) return;
    last2.current = pulse;
    if (!isCalm()) element.current?.animate(LOOK, TIMING);
  }, [pulse]);
  return element;
}

// src/shimmer.module.css
var working4 = "shimmer_working";
var architect = "shimmer_architect";
var text = "shimmer_text";

// src/swipe.ts
var FLICK2 = 0.4;
var SHORTEST3 = 16;
var FAR2 = 1 / 3;
var EDGE = 32;
var GIVE = 0.12;
var LOOSE = 0.35;
var give = (over) => GIVE * over / (over + GIVE / LOOSE);
var ungive = (given) => given * GIVE / LOOSE / (GIVE - given);
function beyondEnds(at5, last2, change2) {
  if (at5 < 0) return -change2(-at5);
  return at5 > last2 ? last2 + change2(at5 - last2) : at5;
}
function goalOf(at5, way, speed, last2) {
  const isFlick = Math.abs(speed) > FLICK2 && Math.abs(way) > SHORTEST3;
  const isOnward = (isFlick ? speed : way) < 0;
  const before4 = Math.floor(at5);
  const part6 = at5 - before4;
  const needed = isFlick ? 0 : FAR2;
  const goal = isOnward ? part6 > needed ? before4 + 1 : before4 : part6 < 1 - needed ? before4 : before4 + 1;
  return Math.min(last2, Math.max(0, goal));
}
function isForNext({ from, way }, scale, count7, width) {
  if (count7 < 2 || scale > 1) return false;
  return from.x >= EDGE && from.x <= width - EDGE && Math.abs(way.x) > Math.abs(way.y);
}
function counted({ hasBefore, hasAfter }, at5, change2) {
  const visible = Number(hasBefore);
  return change2(at5 + visible, visible + Number(hasAfter)) - visible;
}
var pulledTo = (at5, sides) => counted(sides, at5, (at6, last2) => beyondEnds(at6, last2, give));
var pulledFrom = (at5, sides) => counted(sides, at5, (at6, last2) => beyondEnds(at6, last2, ungive));
var stepOf = (at5, way, speed, sides) => counted(sides, at5, (at6, last2) => goalOf(at6, way, speed, last2));

// src/places.tsx
function headerAt(at5, own4) {
  const inside2 = Math.min(own4.length - 1, Math.max(0, at5));
  const [before4, after2] = [Math.floor(inside2), Math.ceil(inside2)];
  if (!own4[before4] && !own4[after2]) return 0;
  if (own4[before4]) return own4[after2] ? 1 : after2 - inside2;
  return before4 - inside2;
}
var FIELDS2 = "input, textarea";
function isFree2(from, all7) {
  if (from.closest("dialog, [data-sideways]")) return false;
  const field3 = from.closest(FIELDS2);
  if (field3 && field3 === document.activeElement) return false;
  if (getSelection()?.isCollapsed === false) return false;
  for (let one = from; one && one !== all7; one = one.parentElement) {
    if (one.hasAttribute("data-yields")) continue;
    if (one.scrollWidth > one.clientWidth && /auto|scroll/.test(getComputedStyle(one).overflowX)) return false;
  }
  return true;
}
function Places({ stops: stops2, current: current3, project: project2, own: own4, onArrive, children }) {
  const all7 = _2(null);
  const pill2 = _2(null);
  const stretch = _2(pulled(current3, 0));
  const moving2 = _2(void 0);
  const goal = _2(current3);
  const shownProject = _2(project2);
  const isKeyboardOpen = useIsKeyboardOpen();
  const elements = () => [...all7.current.querySelectorAll(":scope > [data-place]")];
  const pillParts = () => [...pill2.current?.children ?? []].map((element, index) => [
    element,
    (at5) => {
      const half = isCalm() ? 0 : stretch.current(at5);
      const place9 = at5 + [-half, half, 0][index];
      const width = index === 2 ? 2 * half : 1;
      return { transform: `translateX(${place9 * 100}%) scaleX(${width})` };
    }
  ]);
  const owned = _2(own4);
  owned.current = own4;
  const headerPart = () => [...all7.current.querySelectorAll(":scope > [data-header]")].map((element) => [
    element,
    (at5) => {
      const way = headerAt(at5, owned.current);
      return { transform: way === 0 ? "none" : `translateX(${way * 100}%)` };
    }
  ]);
  const slideFrom = (at5) => {
    moving2.current?.put(at5);
    stretch.current = pulled(at5, 0);
    const parts3 = elements().map((element, index) => [
      element,
      (at6) => ({ transform: at6 === index ? "none" : `translateX(${(index - at6) * 100}%)` })
    ]);
    moving2.current = new Movement([...parts3, ...headerPart(), ...pillParts()], at5, Math.max(0, stops2.length - 1), GIVE);
  };
  const arrive = (place9) => {
    slideFrom(place9);
    onArrive(place9);
    const { activeElement } = document;
    if (activeElement?.closest("nav") || elements()[place9]?.contains(activeElement)) return;
    elements()[place9]?.querySelector("[tabindex]")?.focus({ preventScroll: true });
  };
  const moveTo = (place9, speed) => {
    goal.current = place9;
    const movement = moving2.current;
    const { at: at5 } = movement.now();
    stretch.current = sent(at5, place9, stretch.current(at5));
    void movement.to(place9, speed).then((hasArrived) => hasArrived && newest3.current.arrive(place9));
  };
  const goTo2 = (place9, speed, isAgain = false) => {
    const stop5 = stops2[place9];
    if (!stop5) return moveTo(goal.current);
    moveTo(place9, speed);
    goBeside(isAgain && stop5.again || stop5.route);
  };
  const newest3 = _2({ arrive, goTo: goTo2, stops: stops2 });
  newest3.current = { arrive, goTo: goTo2, stops: stops2 };
  d2(() => {
    const from = goal.current;
    const isOther = shownProject.current !== project2;
    shownProject.current = project2;
    if (!moving2.current || isOther) slideFrom(from);
    if (from === current3 && !isOther) return;
    goal.current = current3;
    if (from === current3 || !mayMove()) return arrive(current3);
    moveTo(current3);
  }, [current3, project2]);
  d2(() => {
    if (moving2.current.now().at === goal.current) slideFrom(goal.current);
  }, [own4.join()]);
  d2(() => {
    const element = all7.current;
    let from = 0;
    const last2 = () => Math.max(0, newest3.current.stops.length - 1);
    const stop5 = follow(element, {
      axis: "x",
      isOurs: (target, _way, isMouse, start2) => {
        if (isMouse || newest3.current.stops.length < 2) return false;
        if (start2.clientX < EDGE || start2.clientX > innerWidth - EDGE) return false;
        return isFree2(target, element);
      },
      onBegin: () => {
        const { at: at5 } = moving2.current.now();
        stretch.current = pulled(at5, stretch.current(at5));
        from = beyondEnds(at5, last2(), ungive);
      },
      onMove: (way) => moving2.current.put(beyondEnds(from - way / element.offsetWidth, last2(), give)),
      onEnd: (way, speed) => {
        const place9 = goalOf(moving2.current.now().at, way, speed, last2());
        newest3.current.goTo(place9, -speed / element.offsetWidth);
      },
      onCancel: () => newest3.current.goTo(goal.current)
    });
    return () => {
      stop5();
      moving2.current.put(goal.current);
    };
  }, []);
  return /* @__PURE__ */ a3("div", { class: page2, children: [
    /* @__PURE__ */ a3("div", { ref: all7, class: `${places} ${isKeyboardOpen ? withoutBar : ""}`, children }),
    stops2.length > 1 && /* @__PURE__ */ a3("nav", { class: bar3, "aria-label": texts_default.places.label.web, hidden: isKeyboardOpen, children: /* @__PURE__ */ a3("ul", { class: stops, children: stops2.map((stop5, index) => /* @__PURE__ */ a3("li", { class: stop, children: [
      /* @__PURE__ */ a3(StopLink, { stop: stop5, isCurrent: index === current3, onOpen: () => goTo2(index, void 0, index === current3) }),
      index === 0 && /* @__PURE__ */ a3("span", { ref: pill2, class: pill, "aria-hidden": "true", children: [
        /* @__PURE__ */ a3("i", {}),
        /* @__PURE__ */ a3("i", {}),
        /* @__PURE__ */ a3("i", {})
      ] })
    ] }, stop5.name)) }) })
  ] });
}
function StopLink({ stop: { name: name8, route, again: again2, count: count7, pulse, isWorking, Icon }, isCurrent, onOpen }) {
  const number5 = usePulse(pulse);
  const open9 = (event) => {
    event.preventDefault();
    onOpen();
  };
  const shown = !isCurrent && count7 && count7.number > 0 ? count7 : void 0;
  const waits5 = shown && `, ${shown.number} ${shown.isCurrent && !shown.isOld ? needYou(shown.number) : "needed you when last seen"}`;
  const label3 = `${name8}${waits5 || ""}${isWorking ? ", works now" : ""}`;
  return /* @__PURE__ */ a3(
    "a",
    {
      class: `${link} ${isWorking ? `${working4} ${working3}` : ""}`,
      href: addressOf(isCurrent && again2 || route),
      "aria-current": isCurrent ? "page" : void 0,
      "aria-label": label3 === name8 ? void 0 : label3,
      onClick: open9,
      children: [
        /* @__PURE__ */ a3("span", { class: sign, children: [
          /* @__PURE__ */ a3(Icon, {}),
          isWorking && /* @__PURE__ */ a3("span", { class: light, children: /* @__PURE__ */ a3(Icon, {}) })
        ] }),
        /* @__PURE__ */ a3("span", { class: text, children: name8 }),
        shown && /* @__PURE__ */ a3("span", { ref: number5, class: `${count} ${shown.isOld ? old2 : ""}`, children: shown.number })
      ]
    }
  );
}
function Place({ isCurrent, children }) {
  return /* @__PURE__ */ a3("div", { class: place2, "data-place": true, inert: !isCurrent, children: /* @__PURE__ */ a3("div", { class: inside, tabIndex: -1, children }) });
}

// src/advice.module.css
var advice = "advice_advice";
var all = "advice_all";

// src/code-block.module.css
var block = "code_block_block";
var box2 = "code_block_box";
var code2 = "code_block_code";
var copy = "code_block_copy";
var copied = "code_block_copied";
var hidden = "code_block_hidden";
var problem3 = "code_block_problem";

// src/code-block.tsx
var TICK_TIME = 2e3;
var PROBLEM_TIME = 4e3;
function CodeBlock({ text: text15 }) {
  const [state9, setState] = s2("idle");
  const timer4 = _2(void 0);
  y2(() => () => clearTimeout(timer4.current), []);
  async function copy3() {
    clearTimeout(timer4.current);
    const copied2 = text15.replace(/\n$/, "");
    try {
      if (!navigator.clipboard) throw new Error("No clipboard");
      await navigator.clipboard.writeText(copied2);
      setState("copied");
      timer4.current = setTimeout(() => setState("idle"), TICK_TIME);
    } catch {
      setState("failed");
      timer4.current = setTimeout(() => setState("idle"), PROBLEM_TIME);
    }
  }
  return /* @__PURE__ */ a3("div", { class: block, children: [
    /* @__PURE__ */ a3("div", { class: box2, children: [
      /* @__PURE__ */ a3("pre", { class: code2, tabIndex: 0, children: /* @__PURE__ */ a3("code", { children: text15 }) }),
      /* @__PURE__ */ a3(
        "button",
        {
          class: `${copy} ${state9 === "copied" ? copied : ""}`,
          type: "button",
          "aria-label": texts_default.code_blocks.copy_button.web,
          title: texts_default.code_blocks.copy_button.web,
          onClick: (event) => {
            event.preventDefault();
            void copy3();
          },
          children: state9 === "copied" ? /* @__PURE__ */ a3(TickIcon, {}) : /* @__PURE__ */ a3(CopyIcon, {})
        }
      )
    ] }),
    /* @__PURE__ */ a3("p", { role: "status", class: state9 === "copied" ? hidden : problem3, children: state9 === "copied" ? texts_default.code_blocks.copied.web : state9 === "failed" ? texts_default.code_blocks.not_copied.web : "" })
  ] });
}

// src/file-picture.module.css
var place3 = "file_picture_place";
var open = "file_picture_open";
var image = "file_picture_image";
var waiting = "file_picture_waiting";
var failed = "file_picture_failed";

// src/pictures.ts
var AT_ONCE = 2;
var MOST = 20;
var sentImage = (project2, image5) => ({ key: `${project2} ${image5}`, read: () => readImage({ type: "sent", project: project2, image: image5 }) });
var seenImage = (project2, file3) => ({ key: `${project2} seen ${file3}`, read: () => readImage({ type: "seen", project: project2, file: file3 }) });
var fileImage = (project2, path3, commit) => ({ key: `${project2} file ${path3}`, read: () => readFileImage(project2, path3), version: commit ?? void 0 });
var all2 = /* @__PURE__ */ new Map();
var loading = 0;
function pictureOf(source) {
  const { key: key2 } = source;
  const picture2 = all2.get(key2) ?? { source, version: source.version, shown: /* @__PURE__ */ new Set() };
  all2.delete(key2);
  all2.set(key2, picture2);
  return picture2;
}
function change(picture2, change2) {
  Object.assign(picture2, change2);
  for (const draw3 of picture2.shown) draw3();
}
function loadNext() {
  for (const picture2 of all2.values()) {
    if (loading >= AT_ONCE) return;
    const { url, isOld, isLoading: isLoading2, hasFailed, isGone, shown } = picture2;
    if ((!url || isOld) && !isLoading2 && !hasFailed && !isGone && shown.size > 0) void load2(picture2);
  }
}
async function load2(picture2) {
  loading += 1;
  picture2.isLoading = true;
  const isNewer = picture2.isOld;
  picture2.isOld = false;
  const read4 = await picture2.source.read().then(
    (blob) => ({ url: URL.createObjectURL(blob), type: blob.type }),
    (error) => error instanceof Gone ? { isGone: true } : { hasFailed: true }
  );
  loading -= 1;
  picture2.isLoading = false;
  if (isNewer && !("url" in read4)) picture2.version = void 0;
  if (isNewer && "url" in read4 && picture2.url) {
    URL.revokeObjectURL(picture2.url);
    picture2.url = void 0;
  }
  if (!picture2.url) change(picture2, read4);
  else if ("url" in read4) URL.revokeObjectURL(read4.url);
  tidy();
  loadNext();
}
function tidy() {
  const unused = [...all2].filter(([, { shown, isLoading: isLoading2 }]) => shown.size === 0 && !isLoading2);
  for (const [key2, { url }] of unused.slice(0, Math.max(0, unused.length - MOST))) {
    if (url) URL.revokeObjectURL(url);
    all2.delete(key2);
  }
}
function give2(project2, image5, blob) {
  const picture2 = pictureOf(sentImage(project2, image5));
  if (!picture2.url) change(picture2, { url: URL.createObjectURL(blob), type: blob.type, hasFailed: false });
  tidy();
}
function usePicture(source, isWanted) {
  const { key: key2, version: version2 } = source;
  const [, draw3] = p2((count7, _3) => count7 + 1, 0);
  y2(() => {
    if (!isWanted) return;
    const picture3 = pictureOf(source);
    if (version2 && picture3.version !== version2) {
      picture3.version = version2;
      picture3.isOld = !!picture3.url || picture3.isLoading;
      picture3.hasFailed = false;
    }
    const drawThis = () => draw3();
    if (picture3.shown.size === 0) picture3.hasFailed = false;
    picture3.shown.add(drawThis);
    drawThis();
    loadNext();
    return () => {
      picture3.shown.delete(drawThis);
      tidy();
    };
  }, [key2, version2, isWanted]);
  const picture2 = isWanted ? all2.get(key2) : void 0;
  return {
    url: picture2?.url,
    type: picture2?.type,
    hasFailed: !!picture2?.hasFailed,
    isGone: !!picture2?.isGone,
    onRetry: () => {
      change(pictureOf(source), { hasFailed: false });
      loadNext();
    },
    onBroken: () => {
      const picture3 = pictureOf(source);
      if (picture3.url) URL.revokeObjectURL(picture3.url);
      change(picture3, { url: void 0, hasFailed: true });
    }
  };
}

// src/file-picture.tsx
var routeOfPlace = ({ path: path3, commit: _3, ...place9 }) => ({ ...place9, isFiles: true, file: path3 });
var NEAR = "100% 0px";
var nameIn = (path3) => path3.slice(path3.lastIndexOf("/") + 1);
function FilePicture({ here: here2, path: path3, name: name8, isInLink }) {
  const place9 = _2(null);
  const [wasNear, setNear] = s2(false);
  const [isLoaded, setLoaded] = s2(false);
  y2(() => {
    const observer = new IntersectionObserver((seen2) => {
      if (seen2.some(({ isIntersecting }) => isIntersecting)) setNear(true);
    }, { root: place9.current.closest("[data-files]"), rootMargin: NEAR });
    observer.observe(place9.current);
    return () => observer.disconnect();
  }, []);
  const { url, hasFailed, onRetry, onBroken } = usePicture(fileImage(here2.project, path3, here2.commit), wasNear);
  const content6 = /* @__PURE__ */ a3($, { children: [
    url && /* @__PURE__ */ a3("img", { class: image, src: url, alt: name8, onLoad: () => setLoaded(true), onError: onBroken }),
    !(url && isLoaded) && /* @__PURE__ */ a3("span", { class: waiting, children: name8 })
  ] });
  return /* @__PURE__ */ a3("span", { ref: place9, class: place3, children: isInLink ? content6 : hasFailed ? /* @__PURE__ */ a3("button", { class: failed, type: "button", onClick: onRetry, children: [
    name8,
    " could not be shown. ",
    /* @__PURE__ */ a3("strong", { children: texts_default.buttons.try_again })
  ] }) : /* @__PURE__ */ a3(
    PageLink,
    {
      class: open,
      to: { ...routeOfPlace(here2), picture: path3 },
      children: content6
    }
  ) });
}

// src/markdown.module.css
var markdown = "markdown_markdown";
var text2 = "markdown_text";
var heading = "markdown_heading";
var first = "markdown_first";
var second = "markdown_second";
var list = "markdown_list";
var quote = "markdown_quote";
var wide = "markdown_wide";
var table = "markdown_table";
var rule = "markdown_rule";
var link2 = "markdown_link";

// src/path-link.module.css
var path = "path_link_path";
var open2 = "path_link_open";
var button3 = "path_link_button";

// src/paths.ts
function knownFilesOf(files4, leftOut, roots) {
  const paths = /* @__PURE__ */ new Set();
  const names4 = /* @__PURE__ */ new Map();
  for (const { path: path3, kind: kind3 } of files4) {
    if (kind3 === "submodule") continue;
    paths.add(path3);
    const name8 = path3.slice(path3.lastIndexOf("/") + 1);
    names4.set(name8, names4.has(name8) ? void 0 : path3);
  }
  return { paths, names: leftOut > 0 ? /* @__PURE__ */ new Map() : names4, roots };
}
function inRepository(path3, { projects, worktrees }) {
  const worktree = worktrees.find((root) => path3.startsWith(root));
  if (worktree) return path3.slice(path3.indexOf("/", worktree.length) + 1);
  const project2 = projects.find((root) => path3.startsWith(root));
  return project2 && path3.slice(project2.length);
}
function fileAt(path3, { paths, names: names4, roots }) {
  if (!path3.includes("/")) return names4.get(path3);
  const own4 = path3.startsWith("/") ? inRepository(path3, roots) : path3;
  return own4 !== void 0 && paths.has(own4) ? own4 : void 0;
}
function targetOf(text15, known3) {
  const whole5 = fileAt(text15, known3);
  if (whole5 !== void 0) return { file: whole5 };
  const [, path3, first5, last2] = /^(.+?):(\d{1,7})(?:[-–](\d{1,7})|:\d{1,7})?$/.exec(text15) ?? [];
  const file3 = path3 === void 0 ? void 0 : fileAt(path3, known3);
  const line9 = Number(first5);
  if (file3 === void 0 || line9 === 0) return void 0;
  return Number(last2) > line9 ? { file: file3, line: line9, lastLine: Number(last2) } : { file: file3, line: line9 };
}
var canHavePath = (text15) => /\S[/.]\S/.test(text15) || /(^|\s)[/.]\w/.test(text15);
function piecesIn(text15, known3) {
  const pieces = [];
  let done2 = 0;
  for (const { 0: word3, index } of text15.matchAll(/\S+/g)) {
    if (!/[/.]/.test(word3)) continue;
    const before4 = /^[("'[{<„“‘«]*/.exec(word3)[0].length;
    const path3 = word3.slice(before4).replace(/[)"'\]}>.,;:!?…“”’»]+$/, "");
    const target = /[/.]/.test(path3) ? targetOf(path3, known3) : void 0;
    if (!target) continue;
    const start2 = index + before4;
    if (start2 > done2) pieces.push({ text: text15.slice(done2, start2) });
    pieces.push({ text: path3, target });
    done2 = start2 + path3.length;
  }
  if (done2 < text15.length) pieces.push({ text: text15.slice(done2) });
  return pieces;
}

// src/path-link.tsx
var Paths = Q(void 0);
var routeTo = ({ project: project2, isFromReview }, target) => ({ project: project2, isFiles: true, ...target, isFromReview });
function PathCode({ text: text15 }) {
  const place9 = T2(Paths);
  const target = place9?.known && targetOf(text15, place9.known);
  const code5 = /* @__PURE__ */ a3("code", { children: text15 });
  return target ? /* @__PURE__ */ a3(PageLink, { class: path, to: routeTo(place9, target), children: code5 }) : code5;
}
function PathText({ text: text15 }) {
  const place9 = T2(Paths);
  const known3 = place9?.known;
  const pieces = A2(() => known3 && piecesIn(text15, known3), [text15, known3]);
  if (!pieces) return /* @__PURE__ */ a3($, { children: text15 });
  return /* @__PURE__ */ a3($, { children: pieces.map(({ text: text16, target }, key2) => target ? /* @__PURE__ */ a3(PageLink, { class: path, to: routeTo(place9, target), children: text16 }, key2) : text16) });
}
function OpenFileButton({ path: path3 }) {
  const place9 = T2(Paths);
  return /* @__PURE__ */ a3("span", { class: open2, children: place9?.known?.paths.has(path3) && /* @__PURE__ */ a3(PageLink, { class: button3, to: routeTo(place9, { file: path3 }), label: `Open ${path3} in Files`, children: /* @__PURE__ */ a3(FileIcon, {}) }) });
}

// src/markdown.tsx
function Markdown({ blocks, file: file3 }) {
  return /* @__PURE__ */ a3("div", { class: `can-select ${markdown}`, "data-markdown": true, children: drawBlocks(blocks, file3) });
}
var drawBlocks = (blocks, file3) => blocks.map((block2, key2) => drawBlock(block2, key2, file3));
function drawBlock(block2, key2, file3) {
  switch (block2.type) {
    case "paragraph":
      return /* @__PURE__ */ a3("p", { class: text2, children: drawInlines(block2.content, file3) }, key2);
    case "heading": {
      const Heading = block2.level <= 2 ? "h3" : "h4";
      const size2 = block2.id === void 0 ? "" : block2.level === 1 ? first : block2.level === 2 ? second : "";
      return /* @__PURE__ */ a3(
        Heading,
        {
          class: `${heading} ${size2}`,
          "data-heading": block2.id,
          tabIndex: block2.id === void 0 ? void 0 : -1,
          children: drawInlines(block2.content, file3)
        },
        key2
      );
    }
    case "code":
      return /* @__PURE__ */ a3(CodeBlock, { text: block2.text }, key2);
    case "quote":
      return /* @__PURE__ */ a3("blockquote", { class: quote, children: drawBlocks(block2.blocks, file3) }, key2);
    case "list": {
      const List2 = block2.items.some((item4) => item4.number !== null) ? "ol" : "ul";
      return /* @__PURE__ */ a3(List2, { class: list, children: block2.items.map((item4, index) => /* @__PURE__ */ a3("li", { value: item4.number ?? void 0, children: drawBlocks(item4.blocks, file3) }, index)) }, key2);
    }
    case "table":
      return /* @__PURE__ */ a3("div", { class: wide, tabIndex: 0, children: /* @__PURE__ */ a3("table", { class: table, children: [
        /* @__PURE__ */ a3("thead", { children: /* @__PURE__ */ a3("tr", { children: block2.head.map((cell, index) => /* @__PURE__ */ a3("th", { children: drawInlines(cell, file3) }, index)) }) }),
        /* @__PURE__ */ a3("tbody", { children: block2.rows.map((row13, index) => /* @__PURE__ */ a3("tr", { children: row13.map((cell, index2) => /* @__PURE__ */ a3("td", { children: drawInlines(cell, file3) }, index2)) }, index)) })
      ] }) }, key2);
    case "rule":
      return /* @__PURE__ */ a3("hr", { class: rule }, key2);
  }
}
function drawInlines(inlines, file3, isInLink = false) {
  return inlines.map((inline, key2) => drawInline(inline, key2, file3, isInLink));
}
function drawInline(inline, key2, file3, isInLink = false) {
  switch (inline.type) {
    case "text":
      return file3 || isInLink || !canHavePath(inline.text) ? inline.text : /* @__PURE__ */ a3(PathText, { text: inline.text }, key2);
    case "code":
      return file3 || isInLink ? /* @__PURE__ */ a3("code", { children: inline.text }, key2) : /* @__PURE__ */ a3(PathCode, { text: inline.text }, key2);
    case "emphasis":
      return /* @__PURE__ */ a3("em", { children: drawInlines(inline.content, file3, isInLink) }, key2);
    case "strong":
      return /* @__PURE__ */ a3("strong", { children: drawInlines(inline.content, file3, isInLink) }, key2);
    case "strikethrough":
      return /* @__PURE__ */ a3("s", { children: drawInlines(inline.content, file3, isInLink) }, key2);
    case "link":
      return /* @__PURE__ */ a3("a", { class: link2, href: inline.address, target: "_blank", rel: "noreferrer", children: drawInlines(inline.content, file3, true) }, key2);
    case "file":
      if (!file3) return drawInlines(inline.content);
      return /* @__PURE__ */ a3(FileLink, { here: file3, path: inline.path, children: drawInlines(inline.content, file3, true) }, key2);
    case "place":
      if (!file3) return drawInlines(inline.content);
      return /* @__PURE__ */ a3(
        "a",
        {
          class: link2,
          href: addressOf(routeOfPlace(file3)),
          onClick: (event) => {
            event.preventDefault();
            const all7 = event.currentTarget.closest("[data-markdown]");
            const heading5 = all7.querySelector(`[data-heading="${CSS.escape(inline.id)}"]`);
            heading5?.scrollIntoView();
            heading5?.focus({ preventScroll: true });
          },
          children: drawInlines(inline.content, file3, true)
        },
        key2
      );
    case "picture":
      if (!file3) return inline.name;
      return /* @__PURE__ */ a3(FilePicture, { here: file3, path: inline.path, name: inline.name, isInLink }, `${key2} ${inline.path}`);
  }
}
function FileLink({ here: here2, path: path3, children }) {
  const to = { ...routeOfPlace(here2), file: path3, line: void 0, lastLine: void 0 };
  const open9 = (event) => {
    event.preventDefault();
    (cameFrom() ? goOver : goBeside)(to);
  };
  return /* @__PURE__ */ a3("a", { class: link2, href: addressOf(to), onClick: open9, children });
}

// src/advice.tsx
function Advices({ all: all7 = [] }) {
  return all7.map(({ who: who2, what: what2, reason }, index) => {
    const hasMore = what2.length > 0 || reason.length > 0;
    return /* @__PURE__ */ a3("div", { class: advice, children: [
      /* @__PURE__ */ a3("p", { children: [
        "☆ ",
        who2,
        hasMore && ":"
      ] }),
      /* @__PURE__ */ a3(Markdown, { blocks: what2 }),
      what2.length > 0 && reason.length > 0 && /* @__PURE__ */ a3("p", { children: [
        texts_default.recommendations.why,
        ":"
      ] }),
      /* @__PURE__ */ a3(Markdown, { blocks: reason })
    ] }, index);
  });
}
function AboutWhole({ all: all7, isOver: isOver2 }) {
  if (!all7?.length) return null;
  return /* @__PURE__ */ a3("div", { class: all, children: [
    /* @__PURE__ */ a3(Advices, { all: all7 }),
    !isOver2 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.recommendations.you_decide })
  ] });
}

// src/approach.module.css
var version = "approach_version";
var questions = "approach_questions";

// src/comment.module.css
var box3 = "comment_box";
var unsent = "comment_unsent";
var placed = "comment_placed";
var place4 = "comment_place";
var earlier = "comment_earlier";

// src/placed.ts
var prefixOf = ({ commit, isNew, file: file3 }) => `${commit} ${isNew ? "new " : ""}${file3} `;
var keyOf2 = (place9) => `${prefixOf(place9)}${place9.line}`;
var nameOf3 = ({ name: name8, number: number5 }) => number5 === null ? name8 : `${name8}:${number5}`;
var find = (all7, place9) => all7.find((one) => keyOf2(one) === keyOf2(place9));
function put(all7, comment3) {
  const text15 = comment3.text.trim();
  const others2 = all7.filter((one) => keyOf2(one) !== keyOf2(comment3));
  return text15 ? [...others2, { ...comment3, text: text15 }] : others2;
}
function sorted(all7) {
  return [...all7].sort((a4, b) => Number(!!a4.isNew) - Number(!!b.isNew) || a4.file - b.file || (a4.line ?? -1) - (b.line ?? -1));
}
function placeIn2(view, other2, place9) {
  if (!!place9.isNew === view.isNew) return place9;
  const file3 = view.files.findIndex((one) => one.name === place9.name);
  if (file3 < 0) return void 0;
  const there = { ...place9, isNew: view.isNew, file: file3 };
  if (place9.line === null) return there;
  const { lines: lines5 } = view.files[file3];
  let line9 = -1;
  if (!place9.isRemoved) {
    line9 = lines5.findIndex(({ kind: kind3, number: number5 }) => kind3 !== "removed" && number5 === place9.number);
  } else {
    const others2 = other2?.files[place9.file]?.lines;
    const text15 = others2?.[place9.line]?.text;
    if (!others2 || text15 === void 0) return void 0;
    const gap2 = gapOf(others2, place9.line);
    line9 = lines5.findIndex((one, index) => one.kind === "removed" && one.text === text15 && gapOf(lines5, index) === gap2);
  }
  return line9 < 0 ? void 0 : { ...there, line: line9 };
}
function gapOf(lines5, index) {
  let same = 0;
  let first5 = lines5[index];
  for (let at5 = index - 1; at5 >= 0; at5--) {
    const line9 = lines5[at5];
    if (line9.kind === "note") continue;
    if (line9.kind === "hunk") break;
    if (line9.kind !== "removed") return `after ${line9.number}, ${same}`;
    if (line9.text === lines5[index].text) same++;
    first5 = line9;
  }
  return `from ${first5.number}, ${same}`;
}
function spread(all7, view, other2) {
  const result3 = { shown: [], hidden: [], originals: /* @__PURE__ */ new Map() };
  const taken = /* @__PURE__ */ new Set();
  const here2 = all7.filter((one) => one.commit === view.commit);
  const isOwn = (one) => !!one.isNew === view.isNew;
  for (const one of [...here2.filter(isOwn), ...here2.filter((one2) => !isOwn(one2))]) {
    const place9 = placeIn2(view, other2, one);
    if (!place9 || taken.has(keyOf2(place9))) {
      result3.hidden.push(one);
      continue;
    }
    taken.add(keyOf2(place9));
    result3.shown.push(place9);
    if (place9 !== one) result3.originals.set(keyOf2(place9), one);
  }
  return result3;
}
var isSame = (some2, others2) => some2.length === others2.length && some2.every((one, index) => one === others2[index]);
var count2 = (comments) => `${comments} ${comments === 1 ? "comment" : "comments"}`;
function requested(all7, commit) {
  const now2 = all7.filter((one) => one.commit === commit);
  const earlier2 = sorted(all7.filter((one) => one.commit !== commit));
  return {
    placed: now2.map(({ file: file3, line: line9, text: text15, isNew = false }) => ({ file: file3, line: line9, text: text15, is_new: isNew })),
    earlier: earlier2.map(({ name: name8, number: number5, isRemoved, text: text15 }) => ({
      file: name8,
      number: number5,
      is_removed: isRemoved,
      text: text15
    }))
  };
}
var LONGEST3 = 64 * 1024;
var tooLongBy = (request2) => Math.max(0, new TextEncoder().encode(JSON.stringify(request2)).length - LONGEST3);

// src/code.ts
var QUOTE = /^ {0,3}> ?/;
var FENCE = /^( {0,3})(`{3,}(?=[^`]*$)|~{3,})/;
var HEADING = /^ {0,3}#{1,6}( |$)/;
var UNDERLINE = /^ {0,3}(=+|-+) *$/;
var RULE = /^ {0,3}([-_*])( *\1){2,} *$/;
var ITEM2 = /^( {0,3}(?:[-+*]|(\d{1,9})[.)]))( +|$)/;
var INDENTED = /^ {4}/;
var isBlank = (text15) => /^ *$/.test(text15);
function partsOf(source) {
  const parts3 = [];
  const containers = [];
  let open9;
  let fence;
  let isApart = false;
  let next3 = 0;
  for (const whole5 of source.split("\n")) {
    let start2 = next3;
    let text15 = whole5;
    const end3 = start2 + whole5.length;
    next3 = end3 + 1;
    const skip = (count7) => {
      start2 += count7;
      text15 = text15.slice(count7);
    };
    const begin = (type2, lines5) => {
      open9 = { type: type2, range: [start2, end3], lines: lines5, isInside: containers.length > 0, isApart };
      parts3.push(open9);
      isApart = false;
    };
    let depth = 0;
    for (const container of containers) {
      const { width, isQuote, isEmpty: isEmpty2 } = container;
      const quote2 = isQuote ? QUOTE.exec(text15) : null;
      if (quote2) skip(quote2[0].length);
      else if (!isQuote && !isEmpty2 && isBlank(text15)) skip(Math.min(width, text15.length));
      else if (!isQuote && !isBlank(text15) && /^ */.exec(text15)[0].length >= width) skip(width);
      else break;
      container.isEmpty = false;
      depth += 1;
    }
    let goesOn = depth === containers.length;
    if (open9 && open9.type !== "text" && goesOn) {
      if (fence) {
        const { sign: sign4, indent } = fence;
        open9.range[1] = end3;
        if (/^ {0,3}(`+|~+) *$/.exec(text15)?.[1]?.startsWith(sign4)) {
          open9 = fence = void 0;
        } else {
          skip(Math.min(indent, /^ */.exec(text15)[0].length));
          open9.lines.push({ start: start2, text: text15 });
        }
        continue;
      }
      if (INDENTED.test(text15) || isBlank(text15)) {
        if (!isBlank(text15)) open9.range[1] = end3;
        skip(Math.min(4, text15.length));
        open9.lines.push({ start: start2, text: text15 });
        continue;
      }
    }
    if (open9 && open9.type !== "text") open9 = fence = void 0;
    let isDone = false;
    while (!isDone && !INDENTED.test(text15)) {
      const isText2 = open9?.type === "text" && goesOn;
      const quote2 = QUOTE.exec(text15);
      const fenced = FENCE.exec(text15);
      const item4 = ITEM2.exec(text15);
      const isEmpty2 = !!item4 && isBlank(text15.slice(item4[0].length));
      if (quote2) {
        containers.length = depth;
        containers.push({ width: 0, isQuote: true, isEmpty: false });
        skip(quote2[0].length);
      } else if (fenced) {
        containers.length = depth;
        begin("code", []);
        fence = { sign: fenced[2], indent: fenced[1].length };
        isDone = true;
        break;
      } else if (HEADING.test(text15) || RULE.test(text15) || isText2 && UNDERLINE.test(text15)) {
        containers.length = depth;
        begin("text", [{ start: start2, text: text15 }]);
        isDone = true;
      } else if (item4 && !(isText2 && (isEmpty2 || (item4[2] ?? "1") !== "1"))) {
        const [, sign4 = "", , space = ""] = item4;
        const width = sign4.length + (isEmpty2 || space.length > 4 ? 1 : space.length);
        containers.length = depth;
        containers.push({ width, isQuote: false, isEmpty: isEmpty2 });
        skip(Math.min(width, text15.length));
      } else {
        break;
      }
      open9 = void 0;
      depth += 1;
      goesOn = true;
    }
    if (isDone) continue;
    if (isBlank(text15)) {
      containers.length = depth;
      open9 = void 0;
      isApart = true;
    } else if (open9) {
      open9.lines.push({ start: start2, text: text15 });
      open9.range[1] = end3;
    } else {
      containers.length = depth;
      const isIndented = INDENTED.test(text15);
      if (isIndented) skip(4);
      begin(isIndented ? "indented" : "text", [{ start: start2, text: text15 }]);
    }
  }
  return parts3;
}
function spansOf(lines5) {
  const text15 = lines5.map((line10) => line10.text).join("\n");
  const runs = /* @__PURE__ */ new Map();
  for (const { 0: { length }, index } of [...text15.matchAll(/`+/g)].reverse()) {
    const places2 = runs.get(length);
    if (places2) places2.push(index);
    else runs.set(length, [index]);
  }
  let line9 = 0;
  let lineStart = 0;
  const placeOf5 = (at5) => {
    while (at5 > lineStart + lines5[line9].text.length) {
      lineStart += lines5[line9].text.length + 1;
      line9 += 1;
    }
    return lines5[line9].start + at5 - lineStart;
  };
  const spans = [];
  const signs = /\\.|`+/gs;
  for (let sign4 = signs.exec(text15); sign4; sign4 = signs.exec(text15)) {
    if (sign4[0].startsWith("\\")) continue;
    const { length } = sign4[0];
    const start2 = sign4.index + length;
    const places2 = runs.get(length) ?? [];
    while (places2.length > 0 && places2.at(-1) < start2) places2.pop();
    const end3 = places2.at(-1);
    if (end3 === void 0) continue;
    signs.lastIndex = end3 + length;
    const code5 = text15.slice(start2, end3).replaceAll("\n", " ");
    const isPadded = code5.startsWith(" ") && code5.endsWith(" ") && !isBlank(code5);
    spans.push({
      range: [placeOf5(sign4.index), placeOf5(end3 + length)],
      text: isPadded ? code5.slice(1, -1) : code5
    });
  }
  return spans;
}
var UNSAFE = /[^\P{Cc}\n]|[\u202a-\u202e\u2066-\u2069]/gu;
var cleaned = (text15) => text15.replaceAll("	", "    ").replace(UNSAFE, "");
function codeIn(text15) {
  if (!/[`~\t]| {4}/.test(text15)) return [];
  const lead = text15.length - text15.trimStart().length;
  const source = cleaned(text15.trim());
  const ranges = partsOf(source).flatMap(({ type: type2, range, lines: lines5 }) => type2 === "text" ? spansOf(lines5).map((span) => span.range) : [range]);
  let at5 = lead;
  let clean = 0;
  const placeOf5 = (goal) => {
    while (clean < goal) {
      clean += cleaned(text15[at5]).length;
      at5 += 1;
    }
    return at5;
  };
  return ranges.map(([start2, end3]) => [placeOf5(start2), placeOf5(end3)]);
}
function withCode(text15, code5) {
  const longest = Math.max(0, ...[...code5.matchAll(/`+/g)].map(([run]) => run.length));
  const sign4 = "`".repeat(longest + 1);
  const inside2 = longest > 0 ? ` ${code5} ` : code5;
  return `${text15}${/\S$/.test(text15) ? " " : ""}${sign4}${inside2}${sign4}`;
}
var ESCAPED = /\\([!-/:-@[-`{-~\n])/g;
function blocksOf(text15) {
  const source = cleaned(text15.trim());
  const blocks = [];
  let content6 = [];
  const add3 = (text16) => {
    const before4 = content6.at(-1);
    if (before4?.type === "text") before4.text += text16;
    else if (text16) content6.push({ type: "text", text: text16 });
  };
  const finish = () => {
    const end3 = content6.at(-1);
    if (end3?.type === "text") {
      end3.text = end3.text.trimEnd();
      if (!end3.text) content6.pop();
    }
    if (content6.length > 0) blocks.push({ type: "paragraph", content: content6 });
    content6 = [];
  };
  for (const { type: type2, range, lines: lines5, isInside, isApart } of partsOf(source)) {
    if (type2 !== "text") {
      finish();
      const text16 = lines5.map((line9) => line9.text).join("\n");
      blocks.push({ type: "code", text: type2 === "indented" ? text16.replace(/\n[ \n]*$/, "") : text16 });
      continue;
    }
    if (isApart) finish();
    if (content6.length > 0) add3("\n");
    let at5 = range[0] === 0 ? 0 : source.lastIndexOf("\n", range[0] - 1) + 1;
    const plain2 = (end3) => {
      const text16 = source.slice(at5, end3).replace(ESCAPED, "$1");
      if (isInside) return add3(text16);
      const isStart = at5 === 0 || source[at5 - 1] === "\n";
      const lines6 = text16.split("\n").map((line9, index, { length }) => {
        const rest5 = index > 0 || isStart ? line9.trimStart() : line9;
        return index < length - 1 ? rest5.trimEnd() : rest5;
      });
      add3(lines6.join("\n"));
    };
    for (const span of spansOf(lines5)) {
      plain2(span.range[0]);
      content6.push({ type: "code", text: span.text });
      at5 = span.range[1];
    }
    plain2(range[1]);
  }
  finish();
  return blocks;
}

// src/text-field.module.css
var frame = "text_field_frame";
var text3 = "text_field_text";
var message = "text_field_message";
var architect2 = "text_field_architect";
var scroll = "text_field_scroll";
var paper = "text_field_paper";
var copy2 = "text_field_copy";
var withButton = "text_field_withButton";
var withStart = "text_field_withStart";
var code3 = "text_field_code";
var fixed = "text_field_fixed";

// src/text-field.tsx
var GROWS = 80;
function TextField({
  value,
  onChange,
  field: field3,
  label: label3,
  placeholder,
  rows: rows5 = 1,
  isFixed = false,
  look = "",
  button: button8,
  start: start2,
  above: above5,
  onKeyDown
}) {
  const own4 = _2(null);
  const text15 = field3 ?? own4;
  const frame2 = _2(null);
  const copy3 = _2(null);
  const height = _2(0);
  const growing = _2(void 0);
  d2(() => {
    fit(text15.current, copy3.current);
    showCursor(text15.current, copy3.current);
    const element = frame2.current;
    const before4 = growing.current?.playState === "running" ? element.offsetHeight : height.current;
    growing.current?.cancel();
    height.current = element.offsetHeight;
    if (!before4 || before4 === height.current || isCalm()) return;
    const heights = [before4, height.current].map((height2) => ({ height: `${height2}px` }));
    growing.current = element.animate(heights, { duration: GROWS, easing: EASE });
  }, [value]);
  y2(() => {
    const watcher = new ResizeObserver(() => {
      if (!text15.current || !copy3.current || !frame2.current) return;
      fit(text15.current, copy3.current);
      if (growing.current?.playState !== "running") height.current = frame2.current.offsetHeight;
    });
    watcher.observe(frame2.current);
    return () => watcher.disconnect();
  }, []);
  const kind3 = `${isFixed ? fixed : ""} ${button8 ? withButton : ""} ${start2 ? withStart : ""}`;
  return /* @__PURE__ */ a3("div", { ref: frame2, class: `${frame} ${kind3} ${look}`, children: [
    above5,
    /* @__PURE__ */ a3("div", { class: scroll, children: /* @__PURE__ */ a3("div", { class: paper, children: [
      /* @__PURE__ */ a3("div", { ref: copy3, class: copy2, style: { "--rows": rows5 }, "aria-hidden": "true", children: /* @__PURE__ */ a3(Copy, { text: value }) }),
      /* @__PURE__ */ a3(
        "textarea",
        {
          ref: text15,
          class: text3,
          rows: 1,
          value,
          placeholder,
          "aria-label": label3,
          readOnly: isFixed,
          onInput: (event) => onChange(event.currentTarget.value),
          onKeyDown
        }
      )
    ] }) }),
    start2,
    button8
  ] });
}
function fit(field3, copy3) {
  copy3.style.minHeight = "";
  copy3.removeAttribute("data-differs");
  field3.style.height = "0";
  const needed = field3.scrollHeight;
  field3.style.height = "";
  const lines5 = copy3.firstElementChild;
  const { paddingTop, paddingBottom } = getComputedStyle(copy3);
  const given = lines5.offsetHeight + parseFloat(paddingTop) + parseFloat(paddingBottom);
  if (Math.abs(needed - given) <= 2) return;
  copy3.style.minHeight = `${needed}px`;
  copy3.setAttribute("data-differs", "");
}
function focusEnd(field3) {
  field3.focus({ preventScroll: true });
  field3.setSelectionRange(field3.value.length, field3.value.length);
  const scroll2 = field3.parentElement.parentElement;
  scroll2.scrollTop = scroll2.scrollHeight;
}
function showCursor(field3, copy3) {
  const scroll2 = copy3.parentElement.parentElement;
  if (document.activeElement !== field3 || scroll2.scrollHeight <= scroll2.clientHeight) return;
  let left5 = field3.selectionEnd;
  if (left5 === field3.value.length) {
    scroll2.scrollTop = scroll2.scrollHeight;
    return;
  }
  const texts = document.createTreeWalker(copy3, NodeFilter.SHOW_TEXT);
  let node = texts.nextNode();
  for (; node && left5 >= node.length; node = texts.nextNode()) left5 -= node.length;
  if (!node) return;
  const range = document.createRange();
  range.setStart(node, left5);
  range.setEnd(node, left5 + 1);
  const letter = range.getBoundingClientRect();
  const room2 = scroll2.getBoundingClientRect();
  if (letter.height === 0) return;
  const more5 = letter.height / 2;
  if (letter.bottom + more5 > room2.bottom) scroll2.scrollTop += letter.bottom + more5 - room2.bottom;
  else if (letter.top - more5 < room2.top) scroll2.scrollTop += letter.top - more5 - room2.top;
}
function Copy({ text: text15 }) {
  const parts3 = A2(() => {
    const parts4 = [];
    let last2 = 0;
    for (const [start2, end3] of codeIn(text15)) {
      parts4.push(text15.slice(last2, start2), /* @__PURE__ */ a3("span", { class: code3, children: text15.slice(start2, end3) }));
      last2 = end3;
    }
    return [...parts4, text15.slice(last2)];
  }, [text15]);
  return /* @__PURE__ */ a3("div", { children: [
    parts3,
    (!text15 || text15.endsWith("\n")) && "​"
  ] });
}

// src/comment.tsx
function CommentBox({ label: label3, value, isFixed, onChange }) {
  const field3 = _2(null);
  d2(() => field3.current.focus(), []);
  return /* @__PURE__ */ a3("label", { class: box3, children: [
    label3,
    /* @__PURE__ */ a3(TextField, { ...{ field: field3, value, isFixed, onChange }, rows: 2 })
  ] });
}
function UnsentComment({ text: text15, count: count7 = 1 }) {
  if (!text15.trim()) return null;
  return /* @__PURE__ */ a3("section", { class: unsent, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: [
      count7 === 1 ? "Your comment was" : `Your ${count7} comments were`,
      " not sent"
    ] }),
    /* @__PURE__ */ a3("p", { class: "can-select", children: text15 })
  ] });
}
function OtherComments({ title: title12, about: about9, where = "", comments, marked, onOpen }) {
  if (comments.length === 0) return null;
  return /* @__PURE__ */ a3("section", { class: `${part} ${earlier}`, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: title12 }),
    /* @__PURE__ */ a3("p", { children: about9 }),
    sorted(comments).map((comment3) => /* @__PURE__ */ a3(
      "button",
      {
        class: placed,
        type: "button",
        "data-marked": keyOf2(comment3) === marked ? "" : void 0,
        onClick: () => onOpen(comment3),
        children: [
          /* @__PURE__ */ a3("span", { class: place4, children: [
            nameOf3(comment3),
            where
          ] }),
          comment3.text
        ]
      },
      keyOf2(comment3)
    ))
  ] });
}

// src/decision.ts
var NO_ANSWER2 = texts_default2.connection.no_answer_text_kept.web;
function useDecision(props, isWaiting, words2) {
  const { frame: frame2, project: project2, isCurrent, decide: decide2 } = props;
  const [sending, setSending] = s2();
  const isSending = sending !== void 0;
  const [problem9, setProblem] = s2("");
  const isShown = _2(true);
  y2(() => () => void (isShown.current = false), []);
  const isStopped = project2.state === "stopped";
  const isOver2 = isCurrent && !isStopped && !isWaiting && !isSending;
  const canSend = isCurrent && !isStopped && isWaiting && !isSending;
  const send4 = async (about9, result3, request2, onSent) => {
    if (!canSend) return;
    setProblem("");
    setSending("decision");
    const failed9 = await decide2(about9, result3, () => carryOut(request2, words2.noAnswer ?? NO_ANSWER2));
    if (failed9 === void 0) {
      onSent();
      if (isShown.current) frame2.onLeave();
      return;
    }
    setProblem(failed9);
    setSending(void 0);
  };
  const stay = async (about9, request2) => {
    if (!canSend) return;
    setProblem("");
    setSending("other");
    const sent2 = () => carryOut(request2, words2.noAnswer ?? NO_ANSWER2);
    setProblem(await decide2(about9, about9 ? null : "", sent2) ?? "");
    setSending(void 0);
  };
  const notice5 = isStopped ? words2.stopped : isOver2 ? words2.over : "";
  return { isSending, isStaying: sending === "other", isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4, stay };
}

// src/drafts.ts
var EMPTY = { options: [], hasOwn: false, own: "", comment: "" };
var keyOf3 = (place9) => `draft ${addressOf(place9)}`;
function readDraft(place9) {
  const text15 = sessionStorage.getItem(keyOf3(place9));
  return text15 === null ? void 0 : JSON.parse(text15);
}
var unstored = /* @__PURE__ */ new Map();
function release(key2) {
  unstored.get(key2)?.();
  unstored.delete(key2);
}
function keepDraft(place9, draft) {
  const key2 = keyOf3(place9);
  try {
    sessionStorage.setItem(key2, JSON.stringify(draft));
    release(key2);
  } catch {
    if (!unstored.has(key2)) unstored.set(key2, hold());
  }
}
function removeDraft(place9) {
  sessionStorage.removeItem(keyOf3(place9));
  release(keyOf3(place9));
}
function answerOf(draft, part6, number5) {
  const own4 = draft.hasOwn || part6.options.length === 0 ? draft.own.trim() : "";
  if (draft.options.length === 0 && !own4) return void 0;
  if (draft.hasOwn && !own4) return void 0;
  const comment3 = draft.options.length > 0 ? draft.comment.trim() : "";
  return { question: number5, options: draft.options, own: own4, comment: comment3 };
}

// src/number.module.css
var number = "number_number";
var link3 = "number_link";

// src/number.tsx
function TaskNumber({ task: task3 }) {
  return /* @__PURE__ */ a3("span", { class: number, children: task3 });
}
function TaskNumbers({ tasks: tasks2 }) {
  return tasks2.map((task3) => /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(TaskNumber, { task: task3 }),
    " "
  ] }, task3));
}
function WorkTitle({ title: title12, tasks: tasks2 = [] }) {
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(TaskNumbers, { tasks: tasks2 }),
    title12
  ] });
}
function TaskLinks({ tasks: tasks2, canShow, onShow }) {
  return tasks2.map((task3, index) => /* @__PURE__ */ a3($, { children: [
    index > 0 && " ",
    canShow(task3) ? /* @__PURE__ */ a3("button", { class: link3, type: "button", "aria-label": `Show task ${task3}`, onClick: () => onShow(task3), children: task3 }) : /* @__PURE__ */ a3(TaskNumber, { task: task3 })
  ] }, task3));
}
function textOf(words2) {
  return words2.map((part6) => part6.type === "text" ? part6.text : part6.tasks.join(", ")).join("");
}
function wordsOf(work2, sections) {
  const items2 = sections?.flatMap(({ open: open9, finished: finished3 }) => [...open9, ...finished3]);
  const item4 = items2?.find((item5) => item5.work === work2);
  return item4 && textOf(item4.words);
}

// src/question-part.module.css
var part2 = "question_part_part";
var only = "question_part_only";
var junction = "question_part_junction";
var several = "question_part_several";
var option = "question_part_option";
var multiple = "question_part_multiple";
var mark = "question_part_mark";
var title3 = "question_part_title";
var more = "question_part_more";
var own3 = "question_part_own";
var stop2 = "question_part_stop";
var comment = "question_part_comment";

// src/recommendation.module.css
var recommendation = "recommendation_recommendation";

// src/recommendation.tsx
function Recommendation({ who: who2, reason }) {
  const hasReason = reason.length > 0;
  return /* @__PURE__ */ a3("div", { class: recommendation, children: [
    /* @__PURE__ */ a3("p", { children: [
      "★ ",
      who2,
      hasReason ? ":" : " this"
    ] }),
    hasReason && /* @__PURE__ */ a3(Markdown, { blocks: reason })
  ] });
}

// src/question-part.tsx
function Part({ part: part6, title: title12, draft, isFixed, above: above5, onChange }) {
  const id = j2();
  const { options: options2, multiple: multiple2 } = part6;
  const hasComment = draft.options.length > 0 || draft.comment !== "" && !draft.hasOwn;
  const choose = (number5) => {
    if (!multiple2) return onChange({ ...draft, options: [number5], hasOwn: false });
    const others2 = draft.options.filter((one) => one !== number5);
    const isNew = others2.length === draft.options.length;
    const chosen3 = isNew ? [...others2, number5].sort((a4, b) => a4 - b) : others2;
    onChange({ ...draft, options: chosen3 });
  };
  const useOwn = (hasOwn, own4) => onChange({ ...draft, own: own4, hasOwn, options: hasOwn && !multiple2 ? [] : draft.options });
  const write3 = (own4) => useOwn(own4.trim() !== "", own4);
  const ownField = _2(null);
  const ownText = /* @__PURE__ */ a3(
    TextField,
    {
      field: ownField,
      label: texts_default.answering.own_answer_label.web,
      rows: options2.length === 0 ? 4 : 1,
      placeholder: texts_default.answering.own_answer,
      value: draft.own,
      isFixed,
      onChange: write3
    }
  );
  return /* @__PURE__ */ a3("section", { class: part2, children: [
    title12 && /* @__PURE__ */ a3("h2", { class: label, children: title12 }),
    /* @__PURE__ */ a3("div", { id: `${id}-text`, children: /* @__PURE__ */ a3(Markdown, { blocks: part6.text }) }),
    part6.note && /* @__PURE__ */ a3(Recommendation, { ...part6.note }),
    /* @__PURE__ */ a3(Advices, { all: part6.advice }),
    above5,
    options2.length === 0 ? /* @__PURE__ */ a3("div", { class: only, children: ownText }) : /* @__PURE__ */ a3(
      "div",
      {
        class: `${junction} ${multiple2 ? multiple : ""}`,
        role: multiple2 ? "group" : "radiogroup",
        "aria-labelledby": `${id}-text`,
        children: [
          multiple2 && /* @__PURE__ */ a3("p", { class: `${several} ${COLORS.quiet}`, children: texts_default.answering.can_choose_several }),
          options2.map((option3, index) => /* @__PURE__ */ a3(
            Option,
            {
              option: option3,
              group: id,
              multiple: multiple2,
              isChosen: draft.options.includes(index + 1),
              isFixed,
              onChoose: () => choose(index + 1)
            },
            index
          )),
          /* @__PURE__ */ a3("div", { class: `${option} ${own3}`, children: [
            /* @__PURE__ */ a3("label", { class: stop2, children: /* @__PURE__ */ a3(
              "input",
              {
                class: mark,
                type: multiple2 ? "checkbox" : "radio",
                name: id,
                "aria-label": texts_default.answering.own_answer_label.web,
                checked: draft.hasOwn,
                disabled: isFixed,
                onChange: (event) => {
                  const hasOwn = event.currentTarget.checked;
                  useOwn(hasOwn, draft.own);
                  if (hasOwn) ownField.current?.focus();
                }
              }
            ) }),
            ownText
          ] })
        ]
      }
    ),
    hasComment && /* @__PURE__ */ a3("label", { class: comment, children: [
      texts_default.answering.optional_comment.web,
      /* @__PURE__ */ a3(
        TextField,
        {
          rows: 2,
          value: draft.comment,
          isFixed,
          onChange: (comment3) => onChange({ ...draft, comment: comment3 })
        }
      )
    ] })
  ] });
}
function Option({ option: option3, group, multiple: multiple2, isChosen, isFixed, onChoose }) {
  const id = j2();
  return /* @__PURE__ */ a3("label", { class: option, children: [
    /* @__PURE__ */ a3(
      "input",
      {
        class: mark,
        type: multiple2 ? "checkbox" : "radio",
        name: group,
        "aria-labelledby": `${id}-title`,
        "aria-describedby": `${id}-more`,
        checked: isChosen,
        disabled: isFixed,
        onChange: onChoose
      }
    ),
    /* @__PURE__ */ a3("div", { id: `${id}-title`, class: title3, children: /* @__PURE__ */ a3(Markdown, { blocks: option3.title }) }),
    /* @__PURE__ */ a3("div", { id: `${id}-more`, class: more, children: [
      option3.recommendations.map((one) => /* @__PURE__ */ a3(Recommendation, { ...one }, one.who)),
      /* @__PURE__ */ a3(Advices, { all: option3.advice }),
      /* @__PURE__ */ a3(Markdown, { blocks: option3.explanation })
    ] })
  ] });
}
function missingIn(parts3, isAnswered) {
  const open9 = isAnswered.flatMap((is, index) => is ? [] : [index + 1]);
  if (open9.length === 0) return "";
  if (parts3.length === 1) {
    return parts3[0]?.options.length ? texts_default.notices.nothing_chosen.web : texts_default.answering.write_answer.web;
  }
  if (open9.length === 1) return `Question ${open9[0]} has no answer yet.`;
  return `The questions ${open9.slice(0, -1).join(", ")} and ${open9.at(-1)} have no answer yet.`;
}

// src/approach.tsx
function ApproachSheet(props) {
  const { project: project2, place: place9, approaches, decided: decided3, isCurrent } = props;
  const { work: work2, version: version2 } = place9;
  const route = { project: project2.id, approach: place9 };
  const [kept] = s2(() => readDraft(route));
  const [drafts, setDrafts] = s2(kept?.parts);
  const [comment3, setComment] = s2(kept?.comment ?? "");
  const [isCommenting, setCommenting] = s2(false);
  const ofWork = approaches?.find((one) => one.work === work2);
  const newer = ofWork && ofWork.version > version2 ? ofWork.version : void 0;
  const open9 = ofWork?.version === version2 ? ofWork : void 0;
  const last2 = _2(kept?.approach);
  if (open9) last2.current = open9;
  const approach = last2.current;
  const byAgent = decided3?.find((one) => one.work === work2 && one.version === version2);
  const decision2 = useDecision(props, !!open9, {
    stopped: texts_default.approach.stopped.web,
    over: newer ? texts_default.notices.newer_approach.web : byAgent?.words ?? texts_default.notices.approach_decided.web
  });
  const { isSending, isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4 } = decision2;
  const toNewer = isOver2 && newer !== void 0 && /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        onClick: () => goOver({ project: project2.id, approach: { work: work2, version: newer } }),
        children: [
          "Show version ",
          newer
        ]
      },
      "newer"
    ),
    /* @__PURE__ */ a3("button", { class: go, type: "button", disabled: true, children: texts_default.buttons.approve }, "approve")
  ] });
  if (!approach) {
    return /* @__PURE__ */ a3(
      Sheet,
      {
        frame: props.frame,
        icon: "approach",
        name: texts_default.approach.title.web,
        actions: /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3("p", { role: "status", children: notice5 }, "why"),
          toNewer
        ] }),
        children: !notice5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.approach.not_here.web })
      }
    );
  }
  const parts3 = drafts ?? approach.parts.map(() => EMPTY);
  const change2 = (parts4, comment4) => {
    setDrafts(parts4);
    setComment(comment4);
    keepDraft(route, { approach, parts: parts4, comment: comment4 });
  };
  const answers = approach.parts.map((part6, index) => answerOf(parts3[index] ?? EMPTY, part6, index + 1));
  const given = answers.filter((answer3) => answer3 !== void 0);
  const missing = missingIn(approach.parts, answers.map((answer3) => answer3 !== void 0));
  const hasComment = comment3.trim() !== "";
  const lonely = isCommenting ? lonelyIn(parts3) : "";
  const about9 = { type: "approach", id: work2, version: version2 };
  const forget2 = () => removeDraft(route);
  const approve = () => send4(about9, "Approved", {
    type: "approve_approach",
    project: project2.id,
    work: work2,
    version: version2,
    answers: given
  }, forget2);
  const sendComment = () => send4(about9, "Sent", {
    type: "comment_approach",
    project: project2.id,
    work: work2,
    version: version2,
    comment: comment3.trim(),
    answers: given
  }, forget2);
  const why2 = !isCurrent ? texts_default.deciding.not_connected.web : notice5 || (isCommenting ? lonely || (given.length > 0 ? texts_default.approach.answers_are_sent.web : "") : hasComment ? texts_default.deciding.unsent_comment : missing);
  const buttons2 = isCommenting ? /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(
      CommentBox,
      {
        label: texts_default.approach.what_has_to_differ.web,
        value: comment3,
        isFixed: isSending,
        onChange: (text15) => change2(parts3, text15)
      },
      "comment"
    ),
    /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        disabled: isSending,
        onClick: () => setCommenting(false),
        children: texts_default.buttons.back.web
      },
      "back"
    ),
    /* @__PURE__ */ a3(
      "button",
      {
        class: go,
        type: "button",
        disabled: !canSend || !hasComment || lonely !== "",
        onClick: sendComment,
        children: isSending ? texts_default.buttons.sending.web : texts_default.buttons.send.web
      },
      "send"
    )
  ] }) : /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        disabled: !canSend,
        onClick: () => setCommenting(true),
        children: texts_default.buttons.comment
      },
      "comment"
    ),
    /* @__PURE__ */ a3(
      "button",
      {
        class: go,
        type: "button",
        disabled: !canSend || hasComment || missing !== "",
        onClick: approve,
        children: isSending ? texts_default.buttons.sending.web : texts_default.buttons.approve
      },
      "approve"
    )
  ] });
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    /* @__PURE__ */ a3("p", { class: newer ? COLORS.warning : COLORS.quiet, role: "status", children: why2 }, "why"),
    isOver2 && /* @__PURE__ */ a3(UnsentComment, { text: comment3 }, "unsent"),
    isOver2 ? toNewer : buttons2
  ] });
  const isSeveral = approach.parts.length > 1;
  return /* @__PURE__ */ a3(Sheet, { frame: props.frame, icon: "approach", name: texts_default.approach.title.web, actions: actions2, children: [
    /* @__PURE__ */ a3("h1", { class: title2, children: /* @__PURE__ */ a3(WorkTitle, { title: approach.from, tasks: approach.tasks }) }),
    /* @__PURE__ */ a3("p", { class: `${version} ${COLORS.quiet}`, children: [
      "Version ",
      version2,
      isOver2 ? "" : ". Nothing has changed yet."
    ] }),
    /* @__PURE__ */ a3(AboutWhole, { all: approach.advice, isOver: isOver2 }),
    /* @__PURE__ */ a3(Markdown, { blocks: approach.text }),
    approach.parts.length > 0 && /* @__PURE__ */ a3("div", { class: questions, children: approach.parts.map((part6, index) => /* @__PURE__ */ a3(
      Part,
      {
        part: part6,
        title: isSeveral ? `Question ${index + 1} of ${approach.parts.length}` : texts_default.question_pane.title.web,
        draft: parts3[index] ?? EMPTY,
        isFixed: isOver2 || isSending,
        onChange: (draft) => change2(parts3.map((one, at5) => at5 === index ? draft : one), comment3)
      },
      index
    )) })
  ] });
}
function lonelyIn(parts3) {
  const name8 = (index) => parts3.length === 1 ? "the question" : `question ${index + 1}`;
  const isEmpty2 = (one) => one.options.length === 0 && !one.own.trim();
  const unfinished3 = parts3.findIndex((one) => one.hasOwn && isEmpty2(one));
  if (unfinished3 >= 0) return `First finish your answer to ${name8(unfinished3)}.`;
  const lonely = parts3.findIndex((one) => one.comment.trim() !== "" && isEmpty2(one));
  if (lonely < 0) return "";
  return `You commented on ${name8(lonely)} without an answer. Choose one, or empty that comment.`;
}

// src/board.module.css
var page3 = "board_page";
var top2 = "board_top";
var row3 = "board_row";
var stop3 = "board_stop";
var count3 = "board_count";
var name2 = "board_name";
var plain = "board_plain";
var content2 = "board_content";
var columns = "board_columns";
var column = "board_column";
var heading2 = "board_heading";
var scroller = "board_scroller";
var cards = "board_cards";
var card = "board_card";
var link4 = "board_link";
var you3 = "board_you";
var bad5 = "board_bad";
var text4 = "board_text";
var title4 = "board_title";
var place5 = "board_place";
var about = "board_about";
var says = "board_says";
var state2 = "board_state";
var line = "board_line";
var ended = "board_ended";
var small3 = "board_small";
var empty = "board_empty";
var number2 = "board_number";

// src/covered.ts
function useCovered({ page: page11, title: title12 }, which) {
  d2(() => {
    const all7 = page11.current;
    all7.style.setProperty("--covered-below", "var(--safe-bottom)");
    const measure = () => all7.style.setProperty("--covered-above", `${title12.current.offsetHeight}px`);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(title12.current, { box: "border-box" });
    return () => observer.disconnect();
  }, [which]);
}

// src/elapsed.module.css
var time = "elapsed_time";
var times = "elapsed_times";

// src/when.ts
var timeOf2 = (at5) => new Date(at5).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
var dayOf = (at5) => new Date(at5).toDateString();
function ageOf2(at5) {
  const minutes = Math.floor((Date.now() - at5) / 6e4);
  if (minutes < 1) return "now";
  if (minutes < 120) return `${minutes} min ago`;
  return minutes < 2880 ? `${Math.floor(minutes / 60)} h ago` : `${Math.floor(minutes / 1440)} days ago`;
}
var durationOf = (since) => exactWords(Date.now() - since);
function exactWords(duration) {
  const all7 = Math.max(0, Math.floor(duration / 1e3));
  const [hours, minutes, seconds] = [Math.floor(all7 / 3600), Math.floor(all7 / 60) % 60, all7 % 60];
  if (hours > 0) return `${hours}h ${minutes}m`;
  return minutes > 0 ? `${minutes}m ${seconds}s` : `${seconds}s`;
}
var stepWords = (duration) => duration < 2e3 ? "" : exactWords(duration);
function durationWords(duration) {
  const seconds = Math.max(0, Math.floor(duration / 1e3));
  const [minutes, hours, days] = [60, 3600, 86400].map((unit) => Math.floor(seconds / unit));
  const two = (large, rest5, unit) => rest5 === 0 ? large : `${large} ${rest5}${unit}`;
  if (days > 0) return two(`${days}d`, hours % 24, "h");
  if (hours > 0) return two(`${hours}h`, minutes % 60, "m");
  return minutes > 0 ? `${minutes}m` : `${seconds}s`;
}
function startOf(at5) {
  const day2 = new Date(at5);
  return `${day2.getDate()} ${day2.toLocaleDateString("en-US", { month: "short" })} ${timeOf2(at5)}`;
}
function dayName(at5) {
  const [day2, now2] = [new Date(at5), /* @__PURE__ */ new Date()];
  if (dayOf(at5) === now2.toDateString()) return texts_default2.conversation.today;
  if (dayOf(at5) === new Date(now2.getFullYear(), now2.getMonth(), now2.getDate() - 1).toDateString()) {
    return texts_default2.conversation.yesterday;
  }
  const year = day2.getFullYear() === now2.getFullYear() ? void 0 : "numeric";
  const name8 = day2.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "long", year });
  return name8.replace(",", "");
}

// src/elapsed.tsx
var counting = /* @__PURE__ */ new Set();
var timer3;
function runOrRest() {
  const isNeeded = counting.size > 0 && document.visibilityState === "visible";
  if (isNeeded) timer3 ??= setInterval(lookAtAll, 1e3);
  else {
    clearInterval(timer3);
    timer3 = void 0;
  }
}
var lookAtAll = () => counting.forEach((look) => look());
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") lookAtAll();
  runOrRest();
});
function useCounting(textNow, isCounting) {
  const [, setText] = s2("");
  const latest = _2(textNow);
  latest.current = textNow;
  y2(() => {
    if (!isCounting) return;
    const look = () => setText(latest.current());
    look();
    counting.add(look);
    runOrRest();
    return () => {
      counting.delete(look);
      runOrRest();
    };
  }, [isCounting]);
  return textNow();
}
var isSince = (time4) => time4?.type === "since";
var wordsNow = (time4) => time4.type === "since" ? durationWords(Date.now() - time4.at) : time4.words;
var roleOf = (isCounting) => isCounting ? "timer" : void 0;
function ElapsedTime({ time: time4, after: after2 = "" }) {
  const text15 = useCounting(() => time4 ? wordsNow(time4) : "", isSince(time4));
  return time4 && /* @__PURE__ */ a3("span", { class: time, role: roleOf(isSince(time4)), children: [
    after2,
    text15
  ] });
}
function Times({ of: { started, ending, total: total2, agents } }) {
  const isCounting = isSince(total2) || isSince(agents);
  const sums = useCounting(() => {
    if (!total2) return "";
    const hasWorked = agents && (agents.type === "over" || agents.at < Date.now());
    return `${wordsNow(total2)} in total${hasWorked ? `, agents worked ${wordsNow(agents)}` : ""}`;
  }, isCounting);
  return /* @__PURE__ */ a3("div", { class: `can-select ${times}`, children: [
    /* @__PURE__ */ a3("p", { children: [
      "Started ",
      startOf(started),
      ending && `, ${ending.words} ${startOf(ending.at)}`
    ] }),
    sums && /* @__PURE__ */ a3("p", { role: roleOf(isCounting), children: sums })
  ] });
}

// src/gliding.module.css
var stage = "gliding_stage";
var copies = "gliding_copies";

// src/gliding.tsx
var TIME = { duration: 200, easing: EASE };
var LEAVING = { duration: 100, easing: "ease-out" };
var meets = (one, other2) => one.left < other2.right && one.right > other2.left && one.top < other2.bottom && one.bottom > other2.top;
var Gliding = class extends x {
  stage = M();
  /** Copies of cards that leave their list, because a list cuts off what is outside of it. */
  copies = M();
  running = [];
  getSnapshotBeforeUpdate({ changes: changes2 }) {
    if (changes2.every((one, index) => one === this.props.changes[index]) || isCalm()) return null;
    const spots = this.spots();
    for (const copy3 of this.copies.current.querySelectorAll("[data-card]")) {
      const place9 = copy3.getBoundingClientRect();
      spots.set(copy3.dataset.card, { card: copy3, list: null, place: place9, isVisible: true });
    }
    return spots.size > 0 ? spots : null;
  }
  componentDidUpdate(_props, _state, before4) {
    if (!before4) return;
    for (const animation of this.running) animation.cancel();
    this.running = [];
    this.copies.current.replaceChildren();
    const after2 = this.spots();
    for (const [key2, to] of after2) {
      const from = before4.get(key2);
      const isSame3 = from?.list === to.list;
      if (from && (isSame3 ? from.isVisible || to.isVisible : from.isVisible && to.isVisible)) this.glide(from, to, isSame3);
      else {
        if (to.isVisible) this.play(to.card, [{ opacity: 0 }, { opacity: 1 }], TIME);
        if (from) this.leave(from);
      }
    }
    for (const [key2, from] of before4) if (!after2.has(key2)) this.leave(from);
  }
  /** Where all cards are now, also on their way. */
  spots() {
    const spots = /* @__PURE__ */ new Map();
    const stage2 = this.stage.current.getBoundingClientRect();
    for (const list9 of this.stage.current.querySelectorAll("[data-list]")) {
      const area = list9.getBoundingClientRect();
      for (const card6 of list9.querySelectorAll("[data-card]")) {
        const place9 = card6.getBoundingClientRect();
        spots.set(card6.dataset.card, { card: card6, list: list9, place: place9, isVisible: meets(place9, area) && meets(place9, stage2) });
      }
    }
    return spots;
  }
  glide({ place: from }, { card: card6, place: to }, isSame3) {
    const [x3, y3] = [from.left - to.left, from.top - to.top];
    if (x3 === 0 && y3 === 0) return;
    const way = [{ transform: `translate(${x3}px, ${y3}px)` }, { transform: "none" }];
    if (isSame3) return this.play(card6, way, TIME);
    this.play(card6, [{ opacity: 0 }, { opacity: 0 }], TIME);
    const copy3 = this.copy(card6, to);
    this.play(copy3, way, TIME, () => copy3.remove());
  }
  leave({ card: card6, place: place9, isVisible: isVisible2 }) {
    if (!isVisible2) return;
    const copy3 = this.copy(card6, place9);
    delete copy3.dataset.card;
    this.play(copy3, [{ opacity: 1 }, { opacity: 0 }], LEAVING, () => copy3.remove());
  }
  copy(card6, { left: left5, top: top5, width, height }) {
    const copy3 = card6.cloneNode(true);
    const stage2 = this.stage.current.getBoundingClientRect();
    Object.assign(copy3.style, {
      position: "absolute",
      left: `${left5 - stage2.left}px`,
      top: `${top5 - stage2.top}px`,
      width: `${width}px`,
      height: `${height}px`
    });
    this.copies.current.append(copy3);
    return copy3;
  }
  play(element, frames, time4, onEnd) {
    const animation = element.animate(frames, time4);
    if (onEnd) animation.onfinish = onEnd;
    this.running.push(animation);
  }
  render({ children }) {
    return /* @__PURE__ */ a3("div", { ref: this.stage, class: stage, children: [
      children,
      /* @__PURE__ */ a3("div", { ref: this.copies, class: copies, "aria-hidden": "true" })
    ] });
  }
};

// src/shown.ts
var afterOf = ({ steps: steps2 }) => steps2 ? ", " : " ";
var milestoneOf = ({ key: key2, title: title12 }) => key2.startsWith("milestone ") ? title12 : void 0;
var keyOf4 = (task3, work2) => task3 === null ? `work ${work2}` : `task ${task3}`;
function shownOf({ sections, overview }) {
  const shown = /* @__PURE__ */ new Map();
  for (const section3 of sections ?? []) {
    for (const item4 of [...section3.open, ...section3.finished]) {
      const { task: task3, work: work2, words: words2 } = item4;
      const agent2 = overview?.agents.find((agent3) => work2 !== null && agent3.work === work2);
      const text15 = textOf(words2);
      const [icon2, state9, after2] = !agent2 || agent2.task === null && task3 !== null ? [item4.icon, text15, " "] : agent2.task === task3 ? [agent2.icon, agent2.does, afterOf(agent2)] : [item4.icon, `${text15}, together with ${agent2.task}`, " "];
      shown.set(keyOf4(task3, work2), { item: item4, section: section3, icon: icon2, state: state9, after: after2, time: item4.time });
    }
  }
  return shown;
}

// src/views.module.css
var switch2 = "views_switch";
var link5 = "views_link";
var part3 = "views_part";
var open3 = "views_open";

// src/views.tsx
var VIEWS = [
  [void 0, texts_default.views.list.web, ListIcon],
  ["board", texts_default.buttons.board, BoardIcon],
  ["graph", texts_default.views.graph.web, GraphIcon]
];
function ViewSwitch({ project: project2, view }) {
  const nav = _2(null);
  d2(() => {
    if (!document.activeElement?.closest("[data-view][inert]")) return;
    nav.current.querySelector("[aria-current]").focus({ preventScroll: true });
  }, [view]);
  return /* @__PURE__ */ a3("nav", { ref: nav, class: switch2, "aria-label": texts_default.views.label.web, children: VIEWS.map(([one, name8, ViewIcon]) => /* @__PURE__ */ a3(PageLink, { class: link5, to: { project: project2, view: one }, isBeside: true, isCurrent: one === view, children: [
    /* @__PURE__ */ a3(ViewIcon, {}),
    name8
  ] }, name8)) });
}
var COVERED = 400;
function ViewPart({ isOpen: isOpen2, ...props }) {
  const [isThere, setThere] = s2(isOpen2);
  d2(() => {
    if (isOpen2) setThere(true);
  }, [isOpen2]);
  return isOpen2 || isThere ? /* @__PURE__ */ a3(Fading, { ...props, isOpen: isOpen2, onGone: () => setThere(false) }) : null;
}
function Fading({ isOpen: isOpen2, hasKeys, project: project2, name: name8, isReplaced: isReplaced2, canSwipe, onKey, children, onGone }) {
  const part6 = _2(null);
  const movement = _2(void 0);
  d2(() => {
    movement.current ??= new Movement(
      [[part6.current, (at5) => ({ opacity: `${1 - at5}` })]],
      isOpen2 && mayMove() ? 1 : 0
    );
    if (!isOpen2 && !mayMove()) return onGone();
    if (isReplaced2) {
      const timer4 = setTimeout(onGone, COVERED);
      return () => clearTimeout(timer4);
    }
    void movement.current.to(isOpen2 ? 0 : 1).then((hasArrived) => hasArrived && !isOpen2 && onGone());
  }, [isOpen2, isReplaced2]);
  const newest3 = _2(onKey);
  newest3.current = onKey;
  y2(() => {
    if (!hasKeys) return;
    const onKeyDown = (event) => {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
      newest3.current?.(event);
      if (event.defaultPrevented || event.key !== "Escape") return;
      event.preventDefault();
      goBeside({ project: project2 });
    };
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  }, [hasKeys, project2]);
  return (
    // A finger that moves sideways here never changes the place, unless it can swipe.
    /* @__PURE__ */ a3(
      "section",
      {
        ref: part6,
        class: `${part3} ${isOpen2 ? open3 : ""}`,
        "aria-label": name8,
        inert: !isOpen2,
        "data-view": true,
        "data-sideways": !canSwipe || void 0,
        children
      }
    )
  );
}

// src/board.tsx
function BoardPage({ isOpen: isOpen2, hasKeys, isReplaced: isReplaced2, project: project2, isStopped, heard, isCurrent, isOld }) {
  return /* @__PURE__ */ a3(ViewPart, { ...{ isOpen: isOpen2, hasKeys, isReplaced: isReplaced2, project: project2 }, name: texts_default.buttons.board, children: /* @__PURE__ */ a3(Board, { ...{ project: project2, isStopped, heard, isCurrent, isOld } }) });
}
function Board({ project: project2, isStopped, heard, isCurrent, isOld }) {
  const page11 = _2(null);
  const top5 = _2(null);
  const board = isStopped ? void 0 : heard.board;
  const hasCards = !!board?.columns.some(({ cards: cards2 }) => cards2.length > 0);
  const shown = A2(() => shownOf(heard), [heard.sections, heard.overview]);
  const { list: list9, inView, show, onScroll, release: release4 } = useColumns(project2, hasCards ? board?.first : void 0);
  useCovered({ page: page11, title: top5 });
  const text15 = isStopped ? texts_default.plan.stopped.web : board ? !hasCards && texts_default.plan.empty.web : isCurrent ? texts_default.board.reading.web : texts_default.board.not_connected.web;
  return /* @__PURE__ */ a3("div", { ref: page11, class: page3, onKeyDown: release4, children: [
    /* @__PURE__ */ a3("div", { ref: top5, class: `${rowGround} ${top2}`, children: board && hasCards && /* @__PURE__ */ a3(Row, { columns: board.columns, inView, onShow: show }) }),
    /* @__PURE__ */ a3("div", { class: `${content2} ${isOld ? old : ""}`, children: board && hasCards && /* @__PURE__ */ a3(Gliding, { changes: [board, heard.sections], children: /* @__PURE__ */ a3(
      "div",
      {
        ref: list9,
        class: columns,
        onScroll,
        onScrollEnd: release4,
        onTouchStart: release4,
        onWheel: release4,
        onPointerDown: release4,
        children: board.columns.map((column4) => /* @__PURE__ */ a3(ColumnOf, { project: project2, column: column4, shown }, column4.column))
      }
    ) }) }),
    text15 && /* @__PURE__ */ a3("p", { class: `${empty} ${COLORS.quiet}`, role: "status", children: text15 })
  ] });
}
function useColumns(project2, first5) {
  const list9 = _2(null);
  const [inView, setInView] = useKeptState(`board ${project2}`, () => void 0, true);
  const goal = _2(void 0);
  const current3 = _2(inView);
  current3.current = inView;
  const elementOf = (column4) => list9.current.querySelector(`[data-column="${column4}"]`);
  const wayTo2 = (element) => element.offsetLeft - parseFloat(getComputedStyle(list9.current).paddingLeft);
  const put3 = (column4, behavior) => {
    goal.current = column4;
    list9.current.scrollTo({ left: wayTo2(elementOf(column4)), behavior });
  };
  const show = (column4) => {
    setInView(column4);
    put3(column4, isCalm() ? "instant" : "smooth");
  };
  const onScroll = () => {
    if (goal.current) return;
    const { scrollLeft } = list9.current;
    const columns3 = [...list9.current.querySelectorAll("[data-column]")];
    const far2 = (element) => Math.abs(wayTo2(element) - scrollLeft);
    const nearest2 = columns3.reduce((best, one) => far2(one) < far2(best) ? one : best);
    setInView(nearest2.dataset.column);
  };
  const release4 = () => goal.current = void 0;
  const isThere = first5 !== void 0;
  d2(() => {
    if (!isThere) return;
    const column4 = inView ?? first5;
    setInView(column4);
    put3(column4, "instant");
    let width = list9.current.clientWidth;
    const observer = new ResizeObserver(() => {
      if (!list9.current || list9.current.clientWidth === width) return;
      width = list9.current.clientWidth;
      if (current3.current) put3(current3.current, "instant");
    });
    observer.observe(list9.current);
    return () => observer.disconnect();
  }, [isThere]);
  return { list: list9, inView, show, onScroll, release: release4 };
}
function Row({ columns: columns3, inView, onShow }) {
  const row13 = _2(null);
  const isFirst2 = _2(true);
  d2(() => {
    const element = row13.current.querySelector("[aria-current]");
    if (!element) return;
    const left5 = element.offsetLeft - (row13.current.clientWidth - element.offsetWidth) / 2;
    row13.current.scrollTo({ left: left5, behavior: isFirst2.current || isCalm() ? "instant" : "smooth" });
    isFirst2.current = false;
  }, [inView]);
  return /* @__PURE__ */ a3("nav", { class: row3, "aria-label": texts_default.board.columns.web, children: /* @__PURE__ */ a3("ul", { ref: row13, children: columns3.map(({ column: column4, name: name8, cards: cards2 }) => /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(
    "button",
    {
      class: `${stop3} ${lookOf(column4, cards2)}`,
      type: "button",
      "aria-current": column4 === inView ? "true" : void 0,
      "aria-label": `${name8}, ${cards2.length}`,
      onClick: () => onShow(column4),
      children: [
        /* @__PURE__ */ a3("span", { class: count3, children: cards2.length }),
        /* @__PURE__ */ a3("span", { class: name2, children: name8 })
      ]
    }
  ) }, column4)) }) });
}
var QUIET2 = `${rest} ${plain}`;
var LOOKS = {
  on_hold: QUIET2,
  next: QUIET2,
  working,
  needs_you: you,
  done: good
};
var lookOf = (column4, cards2) => cards2.length > 0 ? LOOKS[column4] : QUIET2;
var NEWEST = 20;
function ColumnOf({ project: project2, column: { column: column4, name: name8, nothing: nothing3, cards: cards2 }, shown }) {
  const [isAll, setAll] = useKeptState(`board ${project2} ${column4} all`, () => false, true);
  const list9 = _2(null);
  useKeptScroll(list9, `board ${project2} ${column4}`, () => true, true);
  const isCut = column4 === "done" && !isAll && cards2.length > NEWEST;
  return /* @__PURE__ */ a3("section", { class: column, "data-column": column4, "aria-label": name8, children: [
    /* @__PURE__ */ a3("h2", { class: `${heading2} ${lookOf(column4, cards2)}`, children: [
      name8,
      " ",
      /* @__PURE__ */ a3("span", { class: number2, children: cards2.length })
    ] }),
    /* @__PURE__ */ a3("div", { ref: list9, class: scroller, "data-list": true, children: [
      cards2.length === 0 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: nothing3 }),
      /* @__PURE__ */ a3("ul", { class: `${cards} ${column4 === "done" ? small3 : ""}`, children: (isCut ? cards2.slice(0, NEWEST) : cards2).map((card6) => {
        const key2 = keyOf4(card6.task, card6.work);
        const one = shown.get(key2);
        return one && /* @__PURE__ */ a3("li", { "data-card": key2, children: /* @__PURE__ */ a3(Card, { ...{ project: project2, column: column4, card: card6 }, ...one }) }, key2);
      }) }),
      isCut && /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: () => setAll(true), children: [
        "Show all ",
        cards2.length
      ] })
    ] })
  ] });
}
function Card({ project: project2, column: column4, card: card6, item: item4, section: section3, icon: icon2, state: state9, after: after2, time: time4 }) {
  const { task: task3, place: place9 } = card6;
  const isDone = column4 === "done";
  const title12 = /* @__PURE__ */ a3("span", { class: title4, children: [
    place9 && /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("span", { class: place5, children: place9 }),
      " "
    ] }),
    /* @__PURE__ */ a3(TaskNumbers, { tasks: task3 === null ? [] : [task3] }),
    item4.title
  ] });
  const about9 = aboutOf(card6, section3);
  const content6 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(Disc, { icon: item4.icon, isSmall: isDone }),
    isDone ? /* @__PURE__ */ a3("span", { class: ended, children: [
      title12,
      /* @__PURE__ */ a3(ElapsedTime, { time: time4 })
    ] }) : /* @__PURE__ */ a3("span", { class: text4, children: [
      title12,
      about9 && /* @__PURE__ */ a3("span", { class: about, children: about9 }),
      /* @__PURE__ */ a3("span", { class: `${says} ${column4 === "working" ? line : ""} ${colorOf(icon2)}`, children: [
        /* @__PURE__ */ a3("span", { class: state2, children: state9 }),
        /* @__PURE__ */ a3(ElapsedTime, { time: time4, after: after2 })
      ] })
    ] })
  ] });
  if (task3 === null) return /* @__PURE__ */ a3("div", { class: card, children: content6 });
  const [look] = SIGNS[item4.icon];
  const line9 = look === "you" ? you3 : look === "bad" ? bad5 : "";
  return /* @__PURE__ */ a3(PageLink, { class: `${card} ${link4} ${line9}`, to: { project: project2, view: "board", task: task3 }, children: content6 });
}
function aboutOf({ task: task3, with: others2 }, section3) {
  if (task3 === null) return texts_default.board.not_in_plan;
  const group = others2.length > 0 && `with ${others2.join(", ")}`;
  return [group, milestoneOf(section3)].filter(Boolean).join(", ");
}

// src/boxes.module.css
var box4 = "boxes_box";
var row4 = "boxes_row";
var opens = "boxes_opens";

// src/details.module.css
var title5 = "details_title";
var milestone = "details_milestone";
var state3 = "details_state";
var note = "details_note";
var task = "details_task";
var decide = "details_decide";

// src/beside.ts
var placeBelow = (route) => addressOf({ ...route, isInbox: void 0, view: void 0, image: void 0, seen: void 0 });
var groupAt = (route, images4) => ({ place: placeBelow(route), images: [...new Set(images4)] });
function groupOf(groups2, opened2, route, image5) {
  const place9 = placeBelow(route);
  const own4 = opened2 && groups2.get(opened2);
  const found2 = [...own4 ? [own4] : [], ...groups2.values()].find((group) => group.place === place9 && group.images.includes(image5));
  return found2?.images ?? [image5];
}
function besides2(images4, image5) {
  const index = images4.indexOf(image5);
  return index < 0 ? {} : { before: images4[index - 1], after: images4[index + 1] };
}

// src/groups.ts
var Groups = class extends Store {
  all = /* @__PURE__ */ new Map();
  /** The one from which the user has opened an image last. */
  opened;
  set(key2, group) {
    this.all.set(key2, group);
    this.changed();
  }
  remove(key2) {
    this.all.delete(key2);
    this.changed();
  }
};
var groups = new Groups();
function useGroup(place9, images4) {
  const [key2] = s2(() => ({}));
  const group = groupAt(place9, images4);
  d2(() => groups.set(key2, group), [group.place, group.images.join(" ")]);
  d2(() => () => groups.remove(key2), []);
  return () => groups.opened = key2;
}
function useImagesWith(route, image5) {
  useStore(groups);
  return groupOf(groups.all, groups.opened, route, image5);
}

// src/picture.module.css
var images = "picture_images";
var place6 = "picture_place";
var single = "picture_single";
var open4 = "picture_open";
var failed2 = "picture_failed";
var image2 = "picture_image";
var name3 = "picture_name";
var hidden2 = "picture_hidden";
var seen = "picture_seen";
var gone = "picture_gone";

// src/unsent.ts
var DATABASE = "unsent images";
var IMAGES = "images";
var LIFETIME = 7 * 24 * 60 * 60 * 1e3;
var here = /* @__PURE__ */ new Map();
var unstored2 = /* @__PURE__ */ new Map();
var blobOf = (key2) => here.get(key2)?.blob;
var urlOf = (key2) => here.get(key2)?.url;
function finished(request2) {
  return new Promise((resolve, reject2) => {
    request2.onsuccess = () => resolve(request2.result);
    request2.onerror = () => reject2(request2.error);
  });
}
var opened;
async function open5() {
  const request2 = indexedDB.open(DATABASE, 1);
  request2.onupgradeneeded = () => request2.result.createObjectStore(IMAGES);
  const database = await finished(request2);
  database.onclose = () => opened = void 0;
  removeOld(database.transaction(IMAGES, "readwrite").objectStore(IMAGES));
  return database;
}
function removeOld(images4) {
  const request2 = images4.openCursor();
  request2.onsuccess = () => {
    const cursor = request2.result;
    if (!cursor) return;
    if (cursor.value.at < Date.now() - LIFETIME) cursor.delete();
    cursor.continue();
  };
}
async function use(work2) {
  opened ??= open5();
  const failed9 = () => opened = void 0;
  const database = await opened.catch((error) => {
    failed9();
    throw error;
  });
  const transaction = database.transaction(IMAGES, "readwrite");
  const request2 = work2(transaction.objectStore(IMAGES));
  await new Promise((resolve, reject2) => {
    transaction.oncomplete = () => resolve();
    transaction.onabort = transaction.onerror = () => reject2(transaction.error);
  });
  return request2.result;
}
function put2(key2, blob) {
  if (!here.has(key2)) here.set(key2, { blob, url: URL.createObjectURL(blob) });
}
async function keepImage(key2, blob) {
  put2(key2, blob);
  try {
    await use((images4) => images4.put({ blob, at: Date.now() }, key2));
  } catch {
    if (here.has(key2)) unstored2.set(key2, hold());
  }
}
function dropImage(key2) {
  const image5 = here.get(key2);
  if (image5) URL.revokeObjectURL(image5.url);
  here.delete(key2);
  unstored2.get(key2)?.();
  unstored2.delete(key2);
  use((images4) => images4.delete(key2)).catch(() => {
  });
}
async function bringBack(keys) {
  const missing = /* @__PURE__ */ new Set();
  for (const key2 of keys) {
    if (here.has(key2)) continue;
    const found2 = await use((images4) => images4.get(key2)).catch(() => void 0);
    if (found2) put2(key2, found2.blob);
    else missing.add(key2);
  }
  return missing;
}

// src/picture.tsx
var NEAR2 = "75% 0px";
function scrollerOf(element) {
  let one = element.parentElement;
  while (one && !/auto|scroll/.test(getComputedStyle(one).overflowY)) one = one.parentElement;
  return one;
}
var kindOf2 = (count7) => `${images} ${count7 === 1 ? single : ""}`;
function Pictures({ above: above5, images: images4 }) {
  const onOpen = useGroup(above5, images4.map(({ id }) => String(id)));
  if (images4.length === 0) return null;
  return /* @__PURE__ */ a3("ul", { class: kindOf2(images4.length), children: images4.map(({ id, name: name8 }) => /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(Preview, { source: sentImage(above5.project, id), name: name8, to: { ...above5, image: id }, onOpen }) }, id)) });
}
var GONE2 = texts_default.images.not_kept.web;
function SeenPictures({ above: above5, images: images4, all: all7, by }) {
  const onOpen = useGroup(above5, all7 ?? images4.map(({ file: file3 }) => file3));
  if (images4.length === 0) return null;
  return /* @__PURE__ */ a3("ul", { class: `${images} ${seen}`, "aria-label": `Images that ${by} opened`, children: images4.map(({ key: key2, file: file3 }, index) => /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(
    Preview,
    {
      source: seenImage(above5.project, file3),
      name: images4.length === 1 ? `Image that ${by} opened` : `Image ${index + 1} that ${by} opened`,
      to: { ...above5, seen: file3 },
      onOpen
    }
  ) }, key2)) });
}
function Preview({ source, name: name8, to, onOpen }) {
  const place9 = _2(null);
  const [isNear, setNear] = s2(false);
  y2(() => {
    const element = place9.current;
    const options2 = { root: scrollerOf(element), rootMargin: NEAR2 };
    const observer = new IntersectionObserver((seen2) => setNear(seen2.at(-1).isIntersecting), options2);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const { url, hasFailed, isGone, onRetry, onBroken } = usePicture(source, isNear);
  return /* @__PURE__ */ a3("div", { ref: place9, class: place6, children: isGone ? /* @__PURE__ */ a3("p", { class: gone, children: GONE2 }) : hasFailed ? /* @__PURE__ */ a3("button", { class: failed2, type: "button", onClick: onRetry, children: [
    /* @__PURE__ */ a3("span", { class: name3, children: name8 }),
    texts_default.buttons.try_again
  ] }) : /* @__PURE__ */ a3(PageLink, { class: open4, to, label: name8, onOpen, children: url ? /* @__PURE__ */ a3("img", { class: image2, src: url, alt: name8, onError: onBroken }) : /* @__PURE__ */ a3("span", { class: hidden2, children: name8 }) }) });
}
function UnsentPictures({ images: images4 }) {
  if (images4.length === 0) return null;
  return /* @__PURE__ */ a3("ul", { class: kindOf2(images4.length), children: images4.map(({ key: key2, name: name8 }) => {
    const url = urlOf(key2);
    return /* @__PURE__ */ a3("li", { class: place6, children: url ? /* @__PURE__ */ a3("img", { class: image2, src: url, alt: name8 }) : /* @__PURE__ */ a3("span", { class: failed2, children: /* @__PURE__ */ a3("span", { class: name3, children: name8 }) }) }, key2);
  }) });
}

// src/anchored.ts
var ENTRIES = ":scope > [data-entry]";
function useAnchored(list9) {
  const update = _2(() => {
  });
  d2(() => update.current());
  d2(() => {
    const element = list9.current;
    const scroller3 = scrollerOf(element);
    if (!scroller3) return;
    let anchor;
    const top5 = () => scroller3.getBoundingClientRect().top;
    const placeOf5 = (entry3) => entry3.getBoundingClientRect().top - top5() + scroller3.scrollTop;
    const remember = () => {
      const entries = element.querySelectorAll(ENTRIES);
      const edge = top5();
      let [from, to] = [0, entries.length - 1];
      while (from < to) {
        const middle4 = from + to >> 1;
        if (entries[middle4].getBoundingClientRect().bottom > edge) to = middle4;
        else from = middle4 + 1;
      }
      const entry3 = entries[from];
      anchor = entry3 && { entry: entry3, place: placeOf5(entry3) };
    };
    update.current = () => {
      if (anchor?.entry.isConnected) {
        const moved = placeOf5(anchor.entry) - anchor.place;
        if (Math.abs(moved) >= 1) scroller3.scrollTop += moved;
      }
      remember();
    };
    remember();
    scroller3.addEventListener("scroll", remember, { passive: true });
    const observer = new ResizeObserver(() => update.current());
    observer.observe(element);
    return () => {
      update.current = () => {
      };
      scroller3.removeEventListener("scroll", remember);
      observer.disconnect();
    };
  }, []);
}

// src/following.ts
var CLOSE = 4;
function useFollowing(list9, content6, name8) {
  const [follows] = useKeptState(`follows ${name8}`, () => ({ current: true }));
  const [isAtEnd, setAtEnd] = s2(follows.current);
  useKeptScroll(list9, name8, () => !follows.current);
  const toEnd = () => {
    follows.current = true;
    setAtEnd(true);
    const element = list9.current;
    if (element) element.scrollTop = element.scrollHeight;
  };
  const isClose = () => {
    const { scrollHeight, clientHeight, scrollTop } = list9.current;
    return scrollHeight - clientHeight - scrollTop <= CLOSE;
  };
  const wasClosed = _2(false);
  const onFold = (isOpening2) => {
    if (isOpening2) follows.current = false;
    else wasClosed.current = true;
  };
  d2(() => {
    if (wasClosed.current && isClose()) follows.current = true;
    wasClosed.current = false;
    if (follows.current) toEnd();
    else setAtEnd(isClose());
  });
  d2(() => {
    const element = list9.current;
    let last2 = element.scrollTop;
    const onScroll = () => {
      const top5 = element.scrollTop;
      follows.current = isClose() || follows.current && top5 >= last2;
      last2 = top5;
      setAtEnd(follows.current);
    };
    element.addEventListener("scroll", onScroll, { passive: true });
    const observer = new ResizeObserver(() => follows.current ? toEnd() : setAtEnd(isClose()));
    observer.observe(element);
    observer.observe(content6.current);
    return () => {
      element.removeEventListener("scroll", onScroll);
      observer.disconnect();
    };
  }, []);
  return [isAtEnd, toEnd, onFold];
}

// src/log.ts
var numbersOf = (id) => id.split(" ").map(Number);
function compare2(one, other2) {
  const [run, entry3] = numbersOf(one);
  const [otherRun, otherEntry] = numbersOf(other2);
  return run - otherRun || entry3 - otherEntry;
}
function joined(log, { entries, changed: changed4, first: first5 }, before4) {
  const known3 = new Map(log?.entries.map((entry3) => [entry3.id, entry3]));
  const run = first5 === null ? 0 : numbersOf(first5)[0];
  for (const id of known3.keys()) if (numbersOf(id)[0] < run) known3.delete(id);
  const gaps = new Set(log?.gaps.filter((id) => id !== before4 && known3.has(id)));
  const oldest = entries[0]?.id;
  if (oldest !== void 0 && !known3.has(oldest) && oldest !== first5) gaps.add(oldest);
  for (const entry3 of [...changed4, ...entries]) {
    const last2 = known3.get(entry3.id);
    if (!last2 && changed4.includes(entry3)) continue;
    if (!last2 || JSON.stringify(last2) !== JSON.stringify(entry3)) known3.set(entry3.id, entry3);
  }
  const all7 = [...known3.values()].sort((one, other2) => compare2(one.id, other2.id));
  return { entries: all7, gaps: [...gaps] };
}
function runningIn(log) {
  const running2 = log?.entries.filter(({ said: said2, since }) => (
    // A wait for a turn has no state, only a beginning.
    since !== void 0 || said2.type === "line" && said2.state === "running"
  ));
  return running2?.map((entry3) => entry3.id).slice(-50) ?? [];
}
function droppedFrom({ entries, gaps }) {
  const first5 = entries[0];
  return !first5 || gaps.includes(first5.id) ? 0 : numbersOf(first5.id)[1];
}
function rowsOf2({ entries, gaps }, open9) {
  return entries.flatMap((entry3) => {
    const row13 = { type: "entry", entry: entry3, isOpen: entry3.version !== void 0 && open9.includes(entry3.id) };
    return gaps.includes(entry3.id) ? [{ type: "gap", before: entry3.id }, row13] : [row13];
  });
}

// src/changes.module.css
var files = "changes_files";
var total = "changes_total";
var file = "changes_file";
var head2 = "changes_head";
var comment2 = "changes_comment";
var fixed2 = "changes_fixed";
var button4 = "changes_button";
var name4 = "changes_name";
var directory = "changes_directory";
var count4 = "changes_count";
var commented = "changes_commented";
var counts = "changes_counts";
var plus = "changes_plus";
var minus = "changes_minus";
var lines = "changes_lines";
var part4 = "changes_part";
var line2 = "changes_line";
var toRead = "changes_toRead";
var card2 = "changes_card";
var whose = "changes_whose";
var at = "changes_at";
var sign2 = "changes_sign";
var code4 = "changes_code";
var added = "changes_added";
var removed = "changes_removed";
var keyword = "changes_keyword";
var literal = "changes_literal";
var remark = "changes_remark";
var type = "changes_type";
var called = "changes_called";
var changed = "changes_changed";
var hunk = "changes_hunk";
var note2 = "changes_note";
var end = "changes_end";

// src/changes.tsx
var SHORT = 80;
var ROOM = 240;
var PART = 200;
var AHEAD = "2500px";
var LONG = 450;
function Files({ commit, isNew, total: total2, files: files4, comments, marked, onComment }) {
  const [open9] = s2(() => openAtFirst(files4));
  const comment3 = (target) => {
    const element = target instanceof Element ? target.closest("[data-at]") : null;
    const file3 = Number(element?.closest("[data-file]")?.dataset.file);
    const about9 = files4[file3];
    if (!element || !about9) return;
    const at5 = element.dataset.at;
    const line9 = at5 === "file" ? null : Number(at5);
    const { number: number5 = null, kind: kind3 } = (line9 === null ? void 0 : about9.lines[line9]) ?? {};
    onComment({ commit, isNew, file: file3, line: line9, name: about9.name, number: number5, isRemoved: kind3 === "removed" });
  };
  const presses = usePresses(comment3);
  return /* @__PURE__ */ a3("section", { class: `${part} ${files}`, ...presses, children: [
    /* @__PURE__ */ a3("h2", { class: `${section} ${total}`, children: total2 }),
    files4.map((file3, index) => /* @__PURE__ */ a3(
      File,
      {
        file: file3,
        index,
        isOpenAtFirst: open9[index] ?? false,
        comments: comments.filter((one) => one.file === index),
        prefix: prefixOf({ commit, isNew, file: index }),
        marked
      },
      index
    ))
  ] });
}
function usePresses(choose) {
  const press = _2({ time: Infinity, hadSelection: false });
  return {
    onPointerDown: (event) => {
      press.current = { time: event.timeStamp, hadSelection: isSelecting() };
    },
    onClick: (event) => {
      const { time: time4, hadSelection } = press.current;
      press.current = { time: Infinity, hadSelection: false };
      if (hadSelection || isSelecting() || event.timeStamp - time4 > LONG) return;
      choose(event.target);
    },
    onKeyDown: (event) => {
      const { key: key2, target } = event;
      if (!(target instanceof HTMLElement) || target.getAttribute("role") !== "button") return;
      if (key2 === "Enter" || key2 === " ") choose(target);
      else if (key2 === "ArrowDown" || key2 === "ArrowUp") nextLine(target, key2 === "ArrowDown")?.focus();
      else return;
      event.preventDefault();
    },
    onFocusIn: (event) => keepTabStop(event.target)
  };
}
var isSelecting = () => getSelection()?.isCollapsed === false;
var LINE = '[role="button"]';
function nextLine(line9, isDown) {
  const step2 = (from) => isDown ? from.nextElementSibling : from.previousElementSibling;
  for (let one = step2(line9); one; one = step2(one)) if (one.matches(LINE)) return one;
  const part6 = step2(line9.parentElement);
  const lines5 = part6?.querySelectorAll(`:scope > ${LINE}`) ?? [];
  return [...lines5].at(isDown ? 0 : -1);
}
function keepTabStop(target) {
  if (!(target instanceof HTMLElement) || !target.matches(LINE)) return;
  const last2 = target.closest("[data-file]").querySelector(`${LINE}[tabindex="0"]`);
  last2?.setAttribute("tabindex", "-1");
  target.setAttribute("tabindex", "0");
}
function openAtFirst(files4) {
  let room2 = ROOM;
  return files4.map(({ lines: lines5 }) => {
    if (lines5.length > SHORT) return false;
    if (lines5.length > room2) room2 = 0;
    if (room2 === 0) return false;
    room2 -= lines5.length;
    return true;
  });
}
function File({ file: file3, index, isOpenAtFirst, comments, prefix, marked }) {
  const { name: name8, added: added3, removed: removed3, lines: lines5 } = file3;
  const [isOpen2, setOpen] = useKeptState(`file ${prefix}`, () => isOpenAtFirst);
  const place9 = _2(null);
  const button8 = _2(null);
  d2(() => {
    if (isOpen2 || !place9.current || !button8.current) return;
    const isAbove = place9.current.dataset.wasAbove === "true";
    delete place9.current.dataset.wasAbove;
    if (isAbove) place9.current.scrollIntoView({ block: "start" });
  }, [isOpen2]);
  const toggle2 = () => {
    const element = place9.current;
    const isAbove = element.getBoundingClientRect().top < button8.current.getBoundingClientRect().top - 1;
    element.dataset.wasAbove = `${isAbove}`;
    setOpen(!isOpen2);
  };
  const start2 = name8.lastIndexOf("/") + 1;
  const count7 = lines5.filter((line9) => line9.number !== null).length;
  const about9 = [
    count7 > 0 && `${count7.toLocaleString("en")} ${count7 === 1 ? "line" : "lines"}`,
    comments.length > 0 && /* @__PURE__ */ a3("b", { class: commented, children: count2(comments.length) })
  ].filter(Boolean);
  const own4 = comments.find((one) => one.line === null);
  const at5 = marked?.startsWith(prefix) ? marked.slice(prefix.length) : void 0;
  return /* @__PURE__ */ a3("section", { ref: place9, class: file, "data-file": index, children: [
    /* @__PURE__ */ a3("div", { class: head2, "data-marked": isOpen2 && at5 === "null" ? "" : void 0, children: [
      /* @__PURE__ */ a3("h3", { children: /* @__PURE__ */ a3("button", { ref: button8, class: button4, type: "button", "aria-expanded": isOpen2, onClick: toggle2, children: [
        /* @__PURE__ */ a3("span", { class: name4, children: [
          /* @__PURE__ */ a3("span", { class: directory, children: name8.slice(0, start2) }),
          name8.slice(start2),
          !isOpen2 && about9.length > 0 && /* @__PURE__ */ a3("span", { class: count4, children: [
            about9[0],
            about9.length > 1 && /* @__PURE__ */ a3($, { children: [
              ", ",
              about9[1]
            ] })
          ] })
        ] }),
        /* @__PURE__ */ a3(Counts, { added: added3, removed: removed3 })
      ] }) }),
      /* @__PURE__ */ a3(OpenFileButton, { path: name8 }),
      isOpen2 && /* @__PURE__ */ a3("button", { class: comment2, type: "button", "data-at": "file", "aria-label": `Comment on ${name8}`, children: /* @__PURE__ */ a3(CommentIcon, {}) })
    ] }),
    isOpen2 && own4 && /* @__PURE__ */ a3(Card2, { comment: own4 }),
    isOpen2 && /* @__PURE__ */ a3(Lines, { lines: lines5, comments, marked: at5 === void 0 ? NaN : Number(at5) })
  ] });
}
var Counts = ({ added: added3, removed: removed3 }) => /* @__PURE__ */ a3("span", { class: counts, children: [
  added3 > 0 && /* @__PURE__ */ a3("span", { class: plus, children: [
    "+",
    added3
  ] }),
  removed3 > 0 && /* @__PURE__ */ a3("span", { class: minus, children: [
    "−",
    removed3
  ] })
] });
function FilesToRead({ files: files4 }) {
  return /* @__PURE__ */ a3("div", { class: files, children: files4.map(({ name: name8, added: added3, removed: removed3, lines: lines5 }, index) => {
    const start2 = name8.lastIndexOf("/") + 1;
    return /* @__PURE__ */ a3("section", { class: file, children: [
      /* @__PURE__ */ a3("h3", { class: `can-select ${fixed2}`, children: [
        /* @__PURE__ */ a3("span", { class: name4, children: [
          /* @__PURE__ */ a3("span", { class: directory, children: name8.slice(0, start2) }),
          name8.slice(start2)
        ] }),
        /* @__PURE__ */ a3(Counts, { added: added3, removed: removed3 })
      ] }),
      /* @__PURE__ */ a3(Lines, { lines: lines5, comments: [], marked: NaN, isToRead: true })
    ] }, index);
  }) });
}
var Card2 = ({ comment: comment3 }) => /* @__PURE__ */ a3("button", { class: `${placed} ${card2}`, type: "button", "data-at": comment3.line ?? "file", children: [
  /* @__PURE__ */ a3("span", { class: whose, children: [
    texts_default.review.your_comment.web,
    " "
  ] }),
  comment3.text
] });
function useParts(total2, least = 1) {
  const [count7, setCount] = s2(least);
  const end3 = _2(null);
  const isComplete = count7 * PART >= total2;
  y2(() => {
    if (isComplete) return;
    const watcher = new IntersectionObserver(
      (entries) => entries.some((entry3) => entry3.isIntersecting) && setCount(count7 + 1),
      { scrollMargin: AHEAD }
    );
    watcher.observe(end3.current);
    return () => watcher.disconnect();
  }, [count7, isComplete]);
  const starts = Array.from({ length: Math.min(count7, Math.ceil(total2 / PART)) }, (_3, index) => index * PART);
  return { starts, end: end3, isComplete };
}
function Lines({ lines: lines5, comments, marked, isToRead }) {
  const { starts, end: end3, isComplete } = useParts(lines5.length);
  const [digits] = s2(() => `${lines5.reduce((most2, line9) => Math.max(most2, line9.number ?? 0), 0)}`.length);
  const [first5] = s2(() => lines5.findIndex((line9) => line9.number !== null));
  const parts3 = starts.map((start2) => {
    const isHere = (line9) => line9 !== null && line9 >= start2 && line9 < start2 + PART;
    return /* @__PURE__ */ a3(
      Part2,
      {
        lines: lines5,
        start: start2,
        first: first5,
        comments: comments.filter(({ line: line9 }) => isHere(line9)),
        marked: isHere(marked) ? marked : void 0,
        isToRead
      },
      start2
    );
  });
  return /* @__PURE__ */ a3("div", { class: lines, style: { "--digits": Math.max(digits, 2) }, children: [
    parts3,
    !isComplete && /* @__PURE__ */ a3("div", { ref: end3, class: end, children: texts_default.files.more_lines.web })
  ] });
}
var Part2 = class extends x {
  shouldComponentUpdate({ comments, marked }) {
    return marked !== this.props.marked || !isSame(comments, this.props.comments);
  }
  render({ lines: lines5, start: start2, first: first5, comments, marked, isToRead }) {
    return /* @__PURE__ */ a3("div", { class: part4, children: lines5.slice(start2, start2 + PART).flatMap((line9, index) => {
      const at5 = start2 + index;
      const drawn = drawLine(line9, at5, isToRead ? void 0 : { isFirst: at5 === first5, isMarked: at5 === marked });
      const comment3 = comments.find((one) => one.line === at5);
      return comment3 ? [drawn, /* @__PURE__ */ a3(Card2, { comment: comment3 }, `comment ${at5}`)] : [drawn];
    }) });
  }
};
var LOOKS2 = {
  added: ["+", `${line2} ${added}`],
  removed: ["−", `${line2} ${removed}`],
  context: ["", line2]
};
var DEEPEST = 12;
var GROUPS = [void 0, keyword, literal, remark, type, called];
var CHANGED2 = 10;
var classOf = (look) => look < CHANGED2 ? GROUPS[look] : [changed, GROUPS[look - CHANGED2]].filter(Boolean).join(" ");
function drawCode(text15, looks) {
  const pieces = [];
  let start2 = 0;
  for (let index = 0; index < looks.length; index += 2) {
    const end3 = start2 + looks[index];
    const piece = text15.slice(start2, end3);
    const look = classOf(looks[index + 1]);
    pieces.push(look ? /* @__PURE__ */ a3("span", { class: look, children: piece }) : piece);
    start2 = end3;
  }
  pieces.push(text15.slice(start2));
  return pieces;
}
function indentOf(text15) {
  const space = /^[ \t]*/.exec(text15)[0];
  const indent = Math.min(DEEPEST, space.length + space.split("	").length - 1);
  return indent > 0 ? { "--indent": indent } : void 0;
}
function drawLine({ kind: kind3, number: number5, text: text15, looks }, key2, button8) {
  if (kind3 === "note") return /* @__PURE__ */ a3("p", { class: `can-select ${note2}`, children: text15 }, key2);
  if (kind3 === "hunk") {
    const [, from, around = ""] = /^@@ -(\d+)\S* \S+ @@ ?(.*)$/.exec(text15) ?? [];
    if (Number(from) <= 1 && !around) return null;
    return /* @__PURE__ */ a3("p", { class: hunk, children: [
      "⋯ ",
      around
    ] }, key2);
  }
  const [sign4, look] = LOOKS2[kind3];
  const content6 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("span", { class: at, children: number5 }),
    /* @__PURE__ */ a3("span", { class: sign2, children: sign4 }),
    /* @__PURE__ */ a3("span", { class: `can-select ${code4}`, style: indentOf(text15), children: looks ? drawCode(text15, looks) : text15 })
  ] });
  if (!button8) return /* @__PURE__ */ a3("div", { class: `${look} ${toRead}`, children: content6 }, key2);
  const { isFirst: isFirst2, isMarked } = button8;
  return /* @__PURE__ */ a3(
    "div",
    {
      class: look,
      role: "button",
      tabIndex: isFirst2 ? 0 : -1,
      "data-at": key2,
      "data-marked": isMarked ? "" : void 0,
      children: content6
    },
    key2
  );
}

// src/opened.module.css
var whole = "opened_whole";
var text5 = "opened_text";
var files2 = "opened_files";
var box5 = "opened_box";
var wrapped = "opened_wrapped";

// src/steps.module.css
var step = "steps_step";
var done = "steps_done";
var at2 = "steps_at";
var word = "steps_word";

// src/steps.tsx
var LOOKS3 = { done, now: at2, open: void 0 };
function Steps({ steps: steps2 }) {
  return /* @__PURE__ */ a3("ol", { children: steps2.map(({ text: text15, state: state9 }, index) => /* @__PURE__ */ a3("li", { class: `${step} ${LOOKS3[state9] ?? ""}`, "aria-current": state9 === "now" ? "step" : void 0, children: [
    /* @__PURE__ */ a3("span", { class: "can-select", children: text15 }),
    " ",
    /* @__PURE__ */ a3("span", { class: word, children: state9 })
  ] }, index)) });
}

// src/opened.tsx
function WholeEntry({ whole: whole5, version: version2 }) {
  return /* @__PURE__ */ a3("div", { class: whole, children: /* @__PURE__ */ a3(Content, { whole: whole5, version: version2 }) });
}
function Content({ whole: whole5, version: version2 }) {
  switch (whole5.type) {
    case "text":
      return /* @__PURE__ */ a3(Markdown, { blocks: whole5.text });
    case "plain":
      return /* @__PURE__ */ a3("p", { class: `can-select ${text5}`, children: whole5.text });
    case "ended":
      return /* @__PURE__ */ a3($, { children: [
        whole5.error && /* @__PURE__ */ a3("p", { class: `can-select ${text5} ${COLORS.bad}`, children: whole5.error }),
        whole5.denied.length > 0 && /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3("p", { children: [
            texts_default.output.not_allowed.web,
            ":"
          ] }),
          whole5.denied.map((text15, index) => /* @__PURE__ */ a3(Box, { name: texts_default.output.not_allowed.web, text: text15, isWrapped: true }, index))
        ] })
      ] });
    case "call":
      return /* @__PURE__ */ a3(Call, { call: whole5, version: version2 });
  }
}
function Call({ call: call2, version: version2 }) {
  const { target, summary: summary2, steps: steps2, maybe_others, files: files4, more_files, start: start2, left_out, end: end3 } = call2;
  return /* @__PURE__ */ a3($, { children: [
    target && /* @__PURE__ */ a3(Box, { name: texts_default.output.used_on.web, text: target, isWrapped: true }),
    summary2 && /* @__PURE__ */ a3("p", { class: `can-select ${text5}`, children: summary2 }),
    steps2.length > 0 && /* @__PURE__ */ a3(Steps, { steps: steps2 }),
    maybe_others && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.output.maybe_others }),
    files4.length > 0 && /* @__PURE__ */ a3("div", { class: files2, children: /* @__PURE__ */ a3(FilesToRead, { files: files4 }, version2) }),
    more_files > 0 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: [
      more_files,
      " more ",
      more_files === 1 ? "file" : "files",
      " changed"
    ] }),
    start2 && /* @__PURE__ */ a3(Box, { name: texts_default.output.text.web, text: start2 }),
    left_out > 0 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: [
      "… ",
      left_out.toLocaleString("en"),
      " ",
      left_out === 1 ? "line is" : "lines are",
      " only in the files of the run"
    ] }),
    end3 && /* @__PURE__ */ a3(Box, { name: start2 ? texts_default.output.end_of_text.web : texts_default.output.text.web, text: end3 })
  ] });
}
var Box = ({ name: name8, text: text15, isWrapped }) => /* @__PURE__ */ a3("pre", { class: `can-select ${box5} ${isWrapped ? wrapped : ""}`, role: "group", "aria-label": name8, tabIndex: 0, children: text15 });

// src/output.module.css
var output = "output_output";
var inTab = "output_inTab";
var said = "output_said";
var call = "output_call";
var opens2 = "output_opens";
var result = "output_result";
var what = "output_what";
var time2 = "output_time";
var counting2 = "output_counting";
var running = "output_running";
var worked = "output_worked";
var failed3 = "output_failed";
var unfinished = "output_unfinished";
var images2 = "output_images";
var notice4 = "output_notice";
var more2 = "output_more";
var gap = "output_gap";
var toNewest = "output_toNewest";
var newest = "output_newest";

// src/reading-output.ts
var PAUSE3 = 3e3;
function repeat(read4) {
  let timer4;
  let stop5 = () => {
  };
  const next3 = () => {
    clearTimeout(timer4);
    stop5();
    if (document.visibilityState !== "visible") return;
    stop5 = read4(() => timer4 = setTimeout(next3, PAUSE3));
  };
  const onVisible = () => next3();
  next3();
  document.addEventListener("visibilitychange", onVisible);
  return () => {
    document.removeEventListener("visibilitychange", onVisible);
    clearTimeout(timer4);
    stop5();
  };
}
function useOutput(project2, work2, isRunning, canRead) {
  const [read4, setRead] = s2({ work: work2, isLate: false });
  const log = read4.work === work2 ? read4.log : void 0;
  const newest3 = _2(log);
  newest3.current = log;
  y2(() => {
    if (work2 === null || !canRead) return;
    return repeat((goOn) => ask({ type: "read_output", project: project2, work: work2, running: runningIn(newest3.current) }, (answer3) => {
      const isRead = answer3?.type === "output";
      setRead((last2) => {
        const log2 = last2.work === work2 ? last2.log : void 0;
        return { work: work2, log: isRead ? joined(log2, answer3) : log2, isLate: !isRead };
      });
      if (isRunning || !isRead) goOn();
    }));
  }, [project2, work2, isRunning, canRead]);
  if (work2 === null) return void 0;
  const readBefore = (before4) => repeat((goOn) => ask({ type: "read_older_output", project: project2, work: work2, before: before4 }, (answer3) => {
    if (answer3?.type !== "output") return goOn();
    setRead((last2) => last2.work === work2 && last2.log ? { ...last2, log: joined(last2.log, answer3, before4) } : last2);
  }));
  return { project: project2, work: work2, canRead, log, isLate: read4.work === work2 && read4.isLate, readBefore };
}
function useWhole(source, entry3, isOpen2, version2) {
  const { project: project2, work: work2, canRead, wholes } = source;
  const [, setCount] = s2(0);
  const wanted2 = _2(version2);
  wanted2.current = version2;
  const start2 = _2(() => {
  });
  y2(() => {
    if (!isOpen2 || !canRead) return;
    let stop5;
    start2.current = () => {
      if (stop5 || wholes.get(entry3)?.version === wanted2.current) return;
      stop5 = repeat((goOn) => {
        const asked = wanted2.current;
        return ask({ type: "read_entry", project: project2, work: work2, entry: entry3 }, (answer3) => {
          if (answer3?.type !== "entry") return goOn();
          const { whole: whole5, version: version3 } = answer3;
          if (whole5 || !wholes.has(entry3)) wholes.set(entry3, { whole: whole5, version: version3 });
          stop5?.();
          stop5 = void 0;
          setCount((last2) => last2 + 1);
          if (whole5 && wanted2.current !== asked) start2.current();
        });
      });
    };
    start2.current();
    return () => {
      start2.current = () => {
      };
      stop5?.();
    };
  }, [project2, work2, entry3, isOpen2, canRead]);
  y2(() => start2.current(), [version2]);
  return wholes.get(entry3)?.whole;
}

// src/output.tsx
var AHEAD2 = "200px";
function Output({ above: above5, panel: panel2, reading, isRunning }) {
  const list9 = _2(null);
  useAnchored(list9);
  const [isAtEnd, toEnd, onFold] = useFollowing(panel2, list9, `output ${location.hash}`);
  return /* @__PURE__ */ a3("section", { class: `${part} ${inTab}`, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: isRunning ? texts_default.output.newest.web : texts_default.output.last.web }),
    /* @__PURE__ */ a3(
      Entries,
      {
        above: above5,
        list: list9,
        reading,
        onFold,
        isReadAhead: true,
        nothing: isRunning ? texts_default.output.empty : texts_default.output.empty_finished
      }
    ),
    !isAtEnd && isRunning && /* @__PURE__ */ a3("div", { class: toNewest, children: /* @__PURE__ */ a3("button", { class: newest, type: "button", onClick: toEnd, children: texts_default.output.to_newest_button.web }) })
  ] });
}
function LastOutput({ above: above5, work: work2, canRead }) {
  const list9 = _2(null);
  const reading = useOutput(above5.project, work2, false, canRead);
  useAnchored(list9);
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: texts_default.output.last.web }),
    /* @__PURE__ */ a3(Entries, { above: above5, list: list9, reading, nothing: texts_default.output.empty_finished })
  ] });
}
function Entries({ above: above5, list: list9, reading, nothing: nothing3, isReadAhead = false, onFold }) {
  const { project: project2, work: work2, canRead, log, isLate, readBefore } = reading;
  const [open9, setOpen] = useKeptState(`open entries ${project2} ${work2}`, () => []);
  const [isAhead, setAhead] = s2(isReadAhead);
  const [wholes] = s2(() => /* @__PURE__ */ new Map());
  const closed2 = _2(void 0);
  d2(() => {
    const entry3 = closed2.current;
    closed2.current = void 0;
    const scroller3 = entry3 && scrollerOf(entry3);
    if (!scroller3) return;
    const isAbove = entry3.getBoundingClientRect().top < scroller3.getBoundingClientRect().top;
    if (isAbove) entry3.scrollIntoView({ block: "start" });
  }, [open9]);
  const onToggle = (button8, id) => {
    const isOpening2 = !open9.includes(id);
    onFold?.(isOpening2);
    if (!isOpening2) closed2.current = button8.closest("[data-entry]") ?? void 0;
    setOpen(isOpening2 ? [...open9, id] : open9.filter((one) => one !== id));
  };
  const dropped = log && canRead ? droppedFrom(log) : 0;
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("ul", { ref: list9, class: output, children: [
      dropped > 0 && /* @__PURE__ */ a3("li", { class: COLORS.quiet, children: [
        dropped.toLocaleString("en"),
        " earlier ",
        dropped === 1 ? "entry is" : "entries are",
        " not shown"
      ] }, "dropped"),
      log && rowsOf2(log, open9).map((row13) => row13.type === "gap" ? /* @__PURE__ */ a3(
        Gap,
        {
          isAhead: isAhead && canRead,
          canRead,
          onAsk: () => setAhead(true),
          read: () => readBefore(row13.before)
        },
        `before ${row13.before}`
      ) : /* @__PURE__ */ a3(
        Drawn,
        {
          above: above5,
          entry: row13.entry,
          isOpen: row13.isOpen,
          source: { project: project2, work: work2, canRead, wholes },
          onToggle
        },
        row13.entry.id
      )),
      !log?.entries.length && /* @__PURE__ */ a3("li", { class: COLORS.quiet, children: log ? nothing3 : canRead ? texts_default.output.reading.web : texts_default.output.not_connected.web }, "nothing")
    ] }),
    isLate && canRead && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.output.trying_again.web })
  ] });
}
function Gap({ isAhead, canRead, onAsk, read: read4 }) {
  const place9 = _2(null);
  const [isNear, setNear] = s2(false);
  y2(() => {
    const observer = new IntersectionObserver(
      (entries) => setNear(entries.at(-1).isIntersecting),
      { scrollMargin: AHEAD2 }
    );
    observer.observe(place9.current);
    return () => observer.disconnect();
  }, []);
  const [isWanted, setWanted] = s2(false);
  y2(() => void (isAhead && isNear && setWanted(true)), [isAhead, isNear]);
  y2(() => isWanted && canRead ? read4() : void 0, [isWanted, canRead]);
  const ask5 = () => {
    onAsk();
    setWanted(true);
  };
  return (
    // A pull here waits for them, and does not close the sheet, see `sheet.tsx`.
    /* @__PURE__ */ a3("li", { ref: place9, class: gap, "data-reading": isWanted && isNear && canRead ? "" : void 0, children: isAhead || isWanted ? /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.output.reading_earlier.web }) : /* @__PURE__ */ a3("button", { class: key, type: "button", disabled: !canRead, onClick: ask5, children: texts_default.output.show_earlier_button.web }) })
  );
}
var Drawn = class extends x {
  // These are the newest props, also if nothing was drawn again.
  toggle = (event) => this.props.onToggle(event.currentTarget, this.props.entry.id);
  shouldComponentUpdate({ above: above5, entry: entry3, isOpen: isOpen2, source }) {
    const last2 = this.props;
    return entry3 !== last2.entry || isOpen2 !== last2.isOpen || source.canRead !== last2.source.canRead || addressOf(above5) !== addressOf(last2.above);
  }
  render({ above: above5, entry: entry3, isOpen: isOpen2, source }) {
    return /* @__PURE__ */ a3(Line, { above: above5, entry: entry3, isOpen: isOpen2, source, onToggle: this.toggle });
  }
};
var CALLS = {
  running: [running, void 0],
  worked: [worked, void 0],
  failed: [failed3, "failed"],
  unfinished: [unfinished, "not finished"]
};
function StepTime({ since, took }) {
  const isCounting = since !== void 0;
  const text15 = useCounting(() => stepWords(isCounting ? Date.now() - since : took ?? 0), isCounting);
  if (!isCounting && !text15) return null;
  return /* @__PURE__ */ a3("span", { class: `${time2} ${isCounting ? counting2 : ""}`, role: roleOf(isCounting), children: text15 });
}
function Line({ above: above5, entry: { id, said: said2, since, took, version: version2 }, isOpen: isOpen2, source, onToggle }) {
  const whole5 = useWhole(source, id, isOpen2, version2);
  const notice5 = isOpen2 && !whole5 && /* @__PURE__ */ a3("p", { class: `${notice4} ${COLORS.quiet}`, children: whole5 === null ? texts_default.output.entry_gone.web : source.canRead ? texts_default.output.reading_entry.web : texts_default.output.entry_not_connected.web });
  if (said2.type === "text") {
    return /* @__PURE__ */ a3("li", { class: said, "data-entry": true, children: [
      /* @__PURE__ */ a3(Markdown, { blocks: isOpen2 && whole5?.type === "text" ? whole5.text : said2.text }),
      notice5,
      version2 !== void 0 && /* @__PURE__ */ a3("button", { class: `${key} ${more2}`, type: "button", "aria-expanded": isOpen2, onClick: onToggle, children: isOpen2 ? texts_default.output.fold_button.web : texts_default.output.unfold_button.web })
    ] });
  }
  const [look, words2] = said2.state ? CALLS[said2.state] : ["", void 0];
  const result3 = [words2, said2.result].filter(Boolean).join(": ");
  const content6 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("span", { class: what, children: said2.words }),
    result3 && /* @__PURE__ */ a3("span", { class: result, children: result3 }),
    /* @__PURE__ */ a3(StepTime, { since, took })
  ] });
  return /* @__PURE__ */ a3("li", { "data-entry": true, children: [
    version2 === void 0 ? /* @__PURE__ */ a3("div", { class: `can-select ${call} ${look}`, children: content6 }) : /* @__PURE__ */ a3("button", { class: `${call} ${opens2} ${look}`, type: "button", "aria-expanded": isOpen2, onClick: onToggle, children: content6 }),
    notice5,
    isOpen2 && whole5 && /* @__PURE__ */ a3(WholeEntry, { whole: whole5, version: version2 }),
    said2.images.length > 0 && /* @__PURE__ */ a3("div", { class: images2, children: /* @__PURE__ */ a3(SeenPictures, { above: above5, images: said2.images.map((file3) => ({ key: file3, file: file3 })), by: "the agent" }) })
  ] });
}

// src/decisions.ts
function joined2(list9, portion) {
  if (!list9) return portion;
  const known3 = new Set(portion.entries.map(({ id }) => id));
  const entries = [...portion.entries, ...list9.entries.filter(({ id }) => !known3.has(id))];
  entries.sort((one, other2) => other2.id - one.id);
  const [last2, end3] = [list9.entries.at(-1), portion.entries.at(-1)];
  const isAtEnd = !last2 || !end3 || end3.id <= last2.id;
  return { entries, has_more: isAtEnd ? portion.has_more : list9.has_more };
}
function upTo(list9, newest3) {
  const shown = newest3 === void 0 ? list9.entries : list9.entries.filter(({ id }) => id <= newest3);
  return [shown, list9.entries.length - shown.length];
}
function markRead(list9, decision2, andOlder) {
  const isMeant = ({ id }) => id === decision2 || andOlder && id < decision2;
  return { ...list9, entries: list9.entries.map((one) => isMeant(one) ? { ...one, is_read: true } : one) };
}

// src/fold.module.css
var fold = "fold_fold";
var title6 = "fold_title";
var about2 = "fold_about";
var text6 = "fold_text";

// src/fold.tsx
function Fold({ title: title12, blocks }) {
  return (
    // The browser keeps it open, because nothing here sets `open`.
    /* @__PURE__ */ a3("details", { class: fold, children: [
      /* @__PURE__ */ a3("summary", { children: [
        /* @__PURE__ */ a3("span", { class: title6, children: title12 }),
        /* @__PURE__ */ a3("span", { class: about2, children: contentOf(blocks) })
      ] }),
      /* @__PURE__ */ a3("div", { class: text6, children: /* @__PURE__ */ a3(Markdown, { blocks }) })
    ] })
  );
}
function contentOf(blocks) {
  const headings = blocks.flatMap((block2) => block2.type === "heading" ? [textOf2(block2.content)] : []);
  return headings.length > 0 ? headings.join(" · ") : beginningOf(blocks);
}
function beginningOf(blocks) {
  for (const block2 of blocks) {
    const text15 = firstText(block2).trim();
    if (text15) return text15;
  }
  return "";
}
function firstText(block2) {
  switch (block2.type) {
    case "paragraph":
    case "heading":
      return textOf2(block2.content);
    case "code":
      return block2.text;
    case "quote":
      return beginningOf(block2.blocks);
    case "list":
      return beginningOf(block2.items.flatMap((item4) => item4.blocks));
    case "table":
      return block2.head.map(textOf2).join(", ");
    case "rule":
      return "";
  }
}
function textOf2(content6) {
  return content6.map((one) => "content" in one ? textOf2(one.content) : "name" in one ? one.name : one.text).join("");
}

// src/settled.module.css
var new2 = "settled_new";
var all3 = "settled_all";
var who = "settled_who";
var unread = "settled_unread";
var about3 = "settled_about";
var opens3 = "settled_opens";
var decided = "settled_decided";
var text7 = "settled_text";
var read2 = "settled_read";
var older = "settled_older";
var before2 = "settled_before";
var short2 = "settled_short";

// src/settled.tsx
var NO_ANSWER3 = texts_default.connection.no_answer.web;
function NewDecisions({ place: place9, unread: unread2 }) {
  return /* @__PURE__ */ a3(PageLink, { class: new2, to: { ...place9, decisions: true }, children: [
    /* @__PURE__ */ a3(AgentIcon, {}),
    unread2 === 1 ? "1 new decision" : `${unread2} new decisions`
  ] });
}
function AllDecisions({ place: place9 }) {
  return /* @__PURE__ */ a3(PageLink, { class: all3, to: { ...place9, decisions: true }, children: [
    /* @__PURE__ */ a3(AgentIcon, {}),
    texts_default.decisions.window.web
  ] });
}
var left4;
function takeLeft(project2) {
  const shown = left4?.project === project2 ? left4.shown : {};
  left4 = void 0;
  return shown;
}
function DecisionsSheet({ frame: frame2, project: project2, place: place9, isStopped, isCurrent, decisions, sections }) {
  const canRead = isCurrent && !isStopped;
  const [{ list: list9, newest: newest3 }, setShown] = s2(() => takeLeft(project2));
  const [problem9, setProblem] = s2("");
  const [isMarking, setMarking] = s2(false);
  const [attempt, setAttempt] = s2(0);
  const content6 = _2(null);
  const last2 = _2(void 0);
  last2.current = { isOpen: frame2.isOpen, shown: { list: list9, newest: newest3 } };
  d2(() => () => {
    if (last2.current.isOpen) left4 = { project: project2, shown: last2.current.shown };
  }, []);
  const add3 = (portion) => setShown((last3) => {
    const list10 = joined2(last3.list, portion);
    return { list: list10, newest: last3.newest ?? list10.entries[0]?.id };
  });
  y2(() => {
    if (!canRead) return;
    const oldest = last2.current.shown.list?.entries.at(-1)?.id;
    let stop5 = () => {
    };
    const read4 = (before4, known3) => {
      stop5 = ask({ type: "read_settled", project: project2, before: before4 }, (answer3) => {
        if (answer3?.type !== "settled") {
          return setProblem(`The decisions could not be loaded. ${(answer3 && problemIn(answer3)?.[1]) ?? NO_ANSWER3}`);
        }
        const now2 = joined2(known3, answer3);
        const end3 = now2.entries.at(-1)?.id;
        if (now2.has_more && end3 !== void 0 && oldest !== void 0 && end3 > oldest) return read4(end3, now2);
        setProblem("");
        add3(now2);
      });
    };
    read4(null, void 0);
    return () => stop5();
  }, [project2, canRead, decisions?.mark, attempt]);
  const mark6 = (decision2, andOlder) => {
    setMarking(true);
    const request2 = { type: "mark_settled_read", project: project2, decision: decision2, and_older: andOlder };
    ask(request2, (answer3) => {
      setMarking(false);
      if (answer3?.type !== "done") {
        return setProblem(`Nothing was marked. ${(answer3 && problemIn(answer3)?.[1]) ?? NO_ANSWER3}`);
      }
      setProblem("");
      setShown((last3) => ({ ...last3, list: last3.list && markRead(last3.list, decision2, andOlder) }));
    });
  };
  const [entries, waiting3] = list9 ? upTo(list9, newest3) : [[], 0];
  const first5 = entries[0];
  const hasUnread = entries.some(({ is_read }) => !is_read) || !!list9?.has_more && (decisions?.unread ?? 0) > waiting3;
  const showNewer = () => {
    setShown((last3) => ({ ...last3, newest: last3.list?.entries[0]?.id }));
    content6.current?.scrollTo(0, 0);
    content6.current?.focus({ preventScroll: true });
  };
  const inPlan = new Set(sections?.flatMap(({ open: open9, finished: finished3 }) => [...open9, ...finished3].map(({ task: task3 }) => task3)));
  const notice5 = isStopped ? texts_default.decisions.stopped.web : "";
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    /* @__PURE__ */ a3("p", { class: COLORS.quiet, role: "status", children: notice5 }, "notice"),
    problem9 && canRead && /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: () => setAttempt((last3) => last3 + 1), children: texts_default.buttons.try_again }, "again"),
    waiting3 > 0 && /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: showNewer, children: [
      "Show ",
      waiting3,
      " newer"
    ] }, "newer"),
    first5 && hasUnread && /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        disabled: !canRead || isMarking,
        onClick: () => mark6(first5.id, true),
        children: texts_default.decisions.mark_all_as_read
      },
      "all"
    )
  ] });
  return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: "decisions", name: texts_default.decisions.tab, actions: actions2, content: content6, isPlaceKept: true, children: [
    /* @__PURE__ */ a3("h1", { class: title2, children: texts_default.decisions.window.web }),
    !list9 && canRead && !problem9 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.decisions.reading }),
    list9 && !first5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.decisions.empty }),
    /* @__PURE__ */ a3("ul", { children: entries.map((one) => /* @__PURE__ */ a3(
      Entry,
      {
        decision: one,
        project: project2,
        place: place9,
        inPlan,
        canMark: canRead && !isMarking,
        onRead: () => mark6(one.id, false)
      },
      one.id
    )) }),
    list9?.has_more && entries.length > 0 && /* @__PURE__ */ a3(Older, { ...{ project: project2, canRead }, before: entries.at(-1).id, onRead: add3 }, entries.at(-1).id)
  ] });
}
function Entry({ project: project2, decision: decision2, place: place9, inPlan, canMark, onRead }) {
  const { who: who2, at: at5, tasks: tasks2, idea, about: about9, decided: decided3, comment: comment3, changes: changes2, question: question2, answer: answer3, has_several, reason, is_read } = decision2;
  const [task3] = tasks2;
  const isSingle = tasks2.length === 1 && task3 !== void 0 && inPlan.has(task3);
  return /* @__PURE__ */ a3("li", { class: box4, children: [
    /* @__PURE__ */ a3(Who, { words: who2, at: at5, children: !is_read && /* @__PURE__ */ a3("span", { class: unread, children: texts_default.decisions.new.web }) }),
    isSingle || idea !== null ? /* @__PURE__ */ a3(
      PageLink,
      {
        class: `${about3} ${opens3}`,
        to: idea === null ? { ...place9, task: task3 } : { project: project2, isIdeas: true, idea },
        children: /* @__PURE__ */ a3("span", { children: [
          /* @__PURE__ */ a3(TaskNumbers, { tasks: tasks2 }),
          about9
        ] })
      }
    ) : /* @__PURE__ */ a3("p", { class: `can-select ${about3}`, children: [
      /* @__PURE__ */ a3(TaskLinks, { tasks: tasks2, canShow: (one) => inPlan.has(one), onShow: (one) => goTo({ ...place9, task: one }) }),
      " ",
      about9
    ] }),
    decided3 && /* @__PURE__ */ a3("p", { class: `can-select ${decided}`, children: decided3 }),
    /* @__PURE__ */ a3(
      Texts,
      {
        named: [
          [texts_default.decisions.comment, comment3],
          [texts_default.decisions.changes, changes2],
          [has_several ? texts_default.decisions.questions : texts_default.decisions.question, question2],
          [has_several ? texts_default.decisions.answers : texts_default.decisions.answer, answer3],
          [texts_default.decisions.reason, reason]
        ]
      }
    ),
    !is_read && /* @__PURE__ */ a3("button", { class: `${key} ${read2}`, type: "button", disabled: !canMark, onClick: onRead, children: texts_default.decisions.mark_as_read })
  ] });
}
function Who({ words: words2, at: at5, children }) {
  return /* @__PURE__ */ a3("p", { class: `can-select ${who}`, children: [
    words2,
    " ",
    at5 !== void 0 && /* @__PURE__ */ a3("time", { children: [
      dayName(at5),
      ", ",
      timeOf2(at5)
    ] }),
    " ",
    children
  ] });
}
function Texts({ named: named2 }) {
  return named2.map(([name8, blocks]) => blocks.length > 0 && /* @__PURE__ */ a3("div", { class: text7, children: [
    /* @__PURE__ */ a3("h2", { class: label, children: name8 }),
    /* @__PURE__ */ a3(Markdown, { blocks })
  ] }, name8));
}
var AHEAD3 = "600px";
function Older({ project: project2, canRead, before: before4, onRead }) {
  const place9 = _2(null);
  const [isNear, setNear] = s2(false);
  const [hasFailed, setFailed] = s2(false);
  y2(() => {
    const observer = new IntersectionObserver(
      (entries) => setNear(entries.at(-1).isIntersecting),
      { scrollMargin: AHEAD3 }
    );
    observer.observe(place9.current);
    return () => observer.disconnect();
  }, []);
  const isWanted = isNear && canRead && !hasFailed;
  y2(() => {
    if (!isWanted) return;
    return ask({ type: "read_settled", project: project2, before: before4 }, (answer3) => answer3?.type === "settled" ? onRead(answer3) : setFailed(true));
  }, [isWanted]);
  return /* @__PURE__ */ a3("div", { ref: place9, class: older, children: hasFailed ? /* @__PURE__ */ a3("button", { class: key, type: "button", disabled: !canRead, onClick: () => setFailed(false), children: texts_default.decisions.show_older_button.web }) : /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.decisions.loading_older }) });
}
function DecidedByAgents({ details: { approach, answered: answered2, reviewed: reviewed2 } }) {
  if (!approach && answered2.length === 0 && reviewed2.length === 0) return null;
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: texts_default.decisions.window.web }),
    /* @__PURE__ */ a3("ul", { children: [
      approach && /* @__PURE__ */ a3("li", { class: box4, children: [
        /* @__PURE__ */ a3(Who, { words: approach.words }),
        /* @__PURE__ */ a3(Texts, { named: [[texts_default.decisions.comment, approach.comment], [texts_default.decisions.answers, approach.answers]] }),
        /* @__PURE__ */ a3(Fold, { title: `The approach, version ${approach.version}`, blocks: approach.text })
      ] }, "approach"),
      answered2.map(({ words: words2, at: at5, question: question2, answer: answer3, reason }, index) => /* @__PURE__ */ a3("li", { class: box4, children: [
        /* @__PURE__ */ a3(Who, { words: words2, at: at5 }),
        /* @__PURE__ */ a3(Texts, { named: [[texts_default.decisions.question, question2], [texts_default.decisions.answer, answer3], [texts_default.decisions.reason, reason]] })
      ] }, index)),
      reviewed2.map(({ words: words2, at: at5, changes: changes2, reason }, index) => /* @__PURE__ */ a3("li", { class: box4, children: [
        /* @__PURE__ */ a3(Who, { words: words2, at: at5 }),
        /* @__PURE__ */ a3(Texts, { named: [[texts_default.decisions.changes, changes2], [texts_default.decisions.reason, reason]] })
      ] }, `review ${index}`))
    ] })
  ] });
}
function SentBackBefore({ all: all7 }) {
  if (all7.length === 0) return null;
  return /* @__PURE__ */ a3("div", { class: before2, children: all7.map(
    ({ words: words2, changes: changes2, is_long }, index) => is_long ? /* @__PURE__ */ a3(Fold, { title: words2, blocks: changes2 }, index) : /* @__PURE__ */ a3("div", { class: short2, children: [
      /* @__PURE__ */ a3("p", { class: `can-select ${who}`, children: [
        words2,
        ":"
      ] }),
      /* @__PURE__ */ a3(Markdown, { blocks: changes2 })
    ] }, index)
  ) });
}

// src/tabs.module.css
var all4 = "tabs_all";
var list2 = "tabs_list";
var tab = "tabs_tab";
var panel = "tabs_panel";
var marker = "tabs_marker";
var panels = "tabs_panels";

// src/tabs.tsx
function isFree3(from, all7) {
  if (getSelection()?.isCollapsed === false) return false;
  for (let one = from; one && one !== all7; one = one.parentElement) {
    if (one.scrollWidth > one.clientWidth && /auto|scroll/.test(getComputedStyle(one).overflowX)) return false;
  }
  return true;
}
function Tabs({ label: label3, name: name8, tabs, first: first5 }) {
  const id = j2();
  const [chosen3, setChosen] = useKeptState(`tab ${name8}`, () => first5);
  const found2 = tabs.findIndex(({ key: key2 }) => key2 === chosen3);
  const current3 = Math.max(0, found2);
  const last2 = tabs.length - 1;
  const all7 = _2(null);
  const list9 = _2(null);
  const panels2 = _2(null);
  const marker2 = _2(null);
  const movement = _2(void 0);
  const goTo2 = (place9, speed) => {
    void movement.current.to(place9, speed);
    setChosen(tabs[place9].key);
  };
  const newest3 = _2({ goTo: goTo2, current: current3, last: last2 });
  newest3.current = { goTo: goTo2, current: current3, last: last2 };
  d2(() => {
    if (found2 < 0) setChosen(tabs[0].key);
    movement.current?.put(current3);
    const parts3 = [...panels2.current.children].map((panel2, index) => [
      panel2,
      (at5) => ({ transform: at5 === index ? "none" : `translateX(${(index - at5) * 100}%)` })
    ]);
    if (marker2.current) parts3.push([marker2.current, (at5) => ({ transform: `translateX(${at5 * 100}%)` })]);
    movement.current = new Movement(parts3, current3, last2, GIVE);
  }, [tabs.map(({ key: key2 }) => key2).join(" ")]);
  d2(() => {
    const { activeElement } = document;
    if (!activeElement) return;
    const isInList = !!list9.current?.contains(activeElement);
    if (!isInList && !all7.current.contains(activeElement) && !activeElement.contains(all7.current)) return;
    const next3 = (isInList ? list9 : panels2).current.children[current3];
    if (!isInList) {
      next3.setAttribute("data-quiet", "");
      next3.addEventListener("blur", () => next3.removeAttribute("data-quiet"), { once: true });
    }
    next3.focus({ preventScroll: true });
  }, [tabs[current3].key]);
  d2(() => {
    const element = panels2.current;
    let from = 0;
    const stop5 = follow(element, {
      axis: "x",
      isOurs: (target, _way, isMouse, start2) => {
        if (isMouse || newest3.current.last === 0) return false;
        if (start2.clientX < EDGE || start2.clientX > innerWidth - EDGE) return false;
        return isFree3(target, element);
      },
      onBegin: () => from = beyondEnds(movement.current.now().at, newest3.current.last, ungive),
      onMove: (way) => movement.current.put(beyondEnds(from - way / element.offsetWidth, newest3.current.last, give)),
      onEnd: (way, speed) => {
        const place9 = goalOf(movement.current.now().at, way, speed, newest3.current.last);
        newest3.current.goTo(place9, -speed / element.offsetWidth);
      },
      onCancel: () => newest3.current.goTo(newest3.current.current)
    });
    return () => {
      stop5();
      movement.current.put(newest3.current.current);
    };
  }, []);
  const onKeyDown = (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const goals = {
      ArrowLeft: current3 === 0 ? last2 : current3 - 1,
      ArrowRight: current3 === last2 ? 0 : current3 + 1,
      Home: 0,
      End: last2
    };
    const goal = goals[event.key];
    if (goal === void 0) return;
    event.preventDefault();
    goTo2(goal);
  };
  const hasTabs = last2 > 0;
  const idOf = (kind3, { key: key2 }) => `${id}-${kind3}-${key2}`;
  return /* @__PURE__ */ a3("div", { ref: all7, class: all4, children: [
    hasTabs && /* @__PURE__ */ a3("div", { ref: list9, class: list2, role: "tablist", "aria-label": label3, onKeyDown, children: [
      tabs.map((tab2, index) => /* @__PURE__ */ a3(
        "button",
        {
          id: idOf("tab", tab2),
          class: tab,
          type: "button",
          role: "tab",
          "aria-selected": index === current3,
          "aria-controls": idOf("panel", tab2),
          tabIndex: index === current3 ? 0 : -1,
          onClick: () => goTo2(index),
          children: tab2.name
        },
        tab2.key
      )),
      /* @__PURE__ */ a3(
        "span",
        {
          ref: marker2,
          class: marker,
          style: { width: `${100 / tabs.length}%` },
          "aria-hidden": "true"
        },
        "marker"
      )
    ] }, "list"),
    /* @__PURE__ */ a3("div", { ref: panels2, class: panels, children: tabs.map((tab2, index) => /* @__PURE__ */ a3(
      Panel,
      {
        name: `${name8} ${tab2.key}`,
        given: tab2.panel,
        id: idOf("panel", tab2),
        tab: hasTabs ? idOf("tab", tab2) : void 0,
        isCurrent: index === current3,
        children: tab2.content
      },
      tab2.key
    )) }, "panels")
  ] });
}
function Panel({ name: name8, given, id, tab: tab2, isCurrent, children }) {
  const own4 = _2(null);
  useKeptScroll(own4, name8);
  return /* @__PURE__ */ a3(
    "div",
    {
      ref: given ?? own4,
      id,
      class: panel,
      role: tab2 ? "tabpanel" : void 0,
      "aria-labelledby": tab2,
      tabIndex: tab2 ? 0 : -1,
      inert: !isCurrent,
      children
    }
  );
}

// src/details.tsx
var NO_ANSWER4 = texts_default.connection.no_answer.web;
function TaskSheet({ frame: frame2, project: project2, place: place9, view, isCurrent, task: task3, sections, overview, cards: cards2 }) {
  const isStopped = project2.state === "stopped";
  const items2 = new Map(sections?.flatMap(({ open: open9, finished: finished3 }) => [...open9, ...finished3]).map((item5) => [item5.task, item5]));
  const now2 = items2.get(task3);
  const last2 = _2(void 0);
  if (now2) last2.current = now2;
  const item4 = now2 ?? (last2.current?.task === task3 ? last2.current : void 0);
  const isGone = isCurrent && !isStopped && !!sections && !now2;
  const canRead = isCurrent && !isStopped && !!now2;
  const [{ details, problem: problem9, isNewer }, readAgain] = useDetails(project2.id, task3, canRead, [now2, overview]);
  const reading = useOutput(project2.id, details?.work ?? null, !!details?.is_running, canRead);
  const content6 = _2(null);
  const output4 = _2(null);
  const [title12, isCut] = useIsCut(item4?.title);
  const before4 = _2(task3);
  d2(() => {
    if (before4.current === task3) return;
    before4.current = task3;
    content6.current?.scrollTo(0, 0);
    content6.current?.focus({ preventScroll: true });
  }, [task3]);
  const show = (other2) => goOver({ ...place9, task: other2 });
  const canShow = (other2) => other2 !== task3 && items2.has(other2);
  const list9 = (name8, tasks2) => /* @__PURE__ */ a3(Tasks, { ...{ name: name8, tasks: tasks2, items: items2, canShow }, onShow: show });
  const isHere = (need2) => !!need2.about && need2.tasks.includes(task3);
  const handed2 = overview?.with_architect.find(isHere);
  const need = handed2 ?? cards2.find(({ need: need2, result: result3 }) => !result3 && isHere(need2))?.need;
  const notice5 = isGone ? `This task is not in the plan any more.${item4 ? " You see what was known last." : ""}` : isStopped ? texts_default.details.stopped.web : isNewer ? texts_default.details.task_changed.web : "";
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: problem9 && `The details could not be loaded. ${problem9}` }, "problem"),
    /* @__PURE__ */ a3("p", { class: COLORS.quiet, role: "status", children: notice5 }, "notice"),
    problem9 && canRead && /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: readAgain, children: texts_default.buttons.try_again }, "again"),
    !isGone && need && /* @__PURE__ */ a3(Decide, { project: project2.id, view, need, isHanded: !!handed2 })
  ] });
  if (!item4) {
    return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: "needs_instructions", name: texts_default.details.title.web, actions: actions2, content: content6, children: [
      /* @__PURE__ */ a3("h1", { class: title2, children: /* @__PURE__ */ a3(TaskNumber, { task: task3 }) }),
      !notice5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.details.not_here.web })
    ] });
  }
  const [, StateIcon] = SIGNS[item4.icon];
  const top5 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("h1", { ref: title12, class: `${title2} ${title5}`, children: [
      /* @__PURE__ */ a3(TaskNumbers, { tasks: [task3] }),
      item4.title
    ] }),
    details?.milestone && /* @__PURE__ */ a3("p", { class: milestone, children: details.milestone }),
    /* @__PURE__ */ a3("p", { class: `can-select ${state3} ${colorOf(item4.icon)}`, children: [
      /* @__PURE__ */ a3(StateIcon, {}),
      " ",
      item4.words.map((part6) => part6.type === "text" ? part6.text : /* @__PURE__ */ a3(TaskLinks, { tasks: part6.tasks, canShow, onShow: show }))
    ] }),
    details?.times && /* @__PURE__ */ a3(Times, { of: details.times })
  ] });
  const tabsOf = (details2) => {
    const tabs = [{
      key: "overview",
      name: texts_default.details.overview_tab.web,
      content: /* @__PURE__ */ a3($, { children: [
        /* @__PURE__ */ a3(Text, { name: texts_default.details.decision_of_worker, blocks: details2.decision }),
        /* @__PURE__ */ a3(
          Text,
          {
            name: details2.has_failed ? texts_default.details.why_it_failed.web : texts_default.details.summary.web,
            blocks: details2.summary,
            note: details2.result
          }
        ),
        /* @__PURE__ */ a3(Suggestions, { of: details2.suggestions }),
        /* @__PURE__ */ a3(DecidedByAgents, { details: details2 }),
        isCut && /* @__PURE__ */ a3("section", { class: part, children: [
          /* @__PURE__ */ a3("h2", { class: section, children: texts_default.details.task_title.web }),
          /* @__PURE__ */ a3("p", { class: "can-select", children: item4.title })
        ] }),
        /* @__PURE__ */ a3(Text, { name: texts_default.task.description, blocks: details2.description }),
        list9(texts_default.task_links.needs, details2.waits_for),
        list9(texts_default.task_links.needed_by, details2.needed_by),
        /* @__PURE__ */ a3(More, { details: details2, children: details2.group && list9(texts_default.task_links.together.web, details2.group.tasks) })
      ] })
    }];
    if (reading) {
      tabs.push({
        key: "work",
        name: texts_default.details.work_tab.web,
        panel: output4,
        content: /* @__PURE__ */ a3($, { children: [
          details2.steps.length > 0 && /* @__PURE__ */ a3("section", { class: part, children: [
            /* @__PURE__ */ a3("h2", { class: section, children: texts_default.output.steps }),
            /* @__PURE__ */ a3(
              Steps,
              {
                steps: details2.steps.map((text15, index) => ({ text: text15, state: stateOf2(index, details2.steps_done) }))
              }
            )
          ] }),
          /* @__PURE__ */ a3(
            Output,
            {
              above: { ...place9, project: project2.id, task: task3 },
              panel: output4,
              reading,
              isRunning: details2.is_running
            },
            reading.work
          )
        ] })
      });
    }
    if (details2.specification.length > 0) {
      tabs.push({
        key: "instructions",
        name: texts_default.task.instructions,
        content: /* @__PURE__ */ a3(Markdown, { blocks: details2.specification })
      });
    }
    return tabs;
  };
  return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: item4.icon, name: texts_default.details.title.web, actions: actions2, top: top5, isFilled: !!details, content: content6, children: [
    !details && !problem9 && canRead && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.details.reading.web }),
    details && // Another task begins with its own tab, at the top, and its output at the end.
    /* @__PURE__ */ a3(
      Tabs,
      {
        label: texts_default.details.label.web,
        name: `task ${project2.id} ${task3}`,
        tabs: tabsOf(details),
        first: details.is_running ? "work" : "overview"
      },
      task3
    )
  ] });
}
var stateOf2 = (index, done2) => index < done2 ? "done" : index === done2 ? "now" : "open";
var DECIDE = {
  question: texts_default.buttons.answer,
  approach: texts_default.details.look_at_approach_button.web,
  review: texts_default.details.review_button.web,
  work: texts_default.details.try_again_or_cancel_button.web
};
function Decide({ project: project2, view, need, isHanded }) {
  const to = sheetOf(project2, need);
  const name8 = need.about && DECIDE[need.about.type];
  if (!to || !name8) return /* @__PURE__ */ a3("p", { class: COLORS.warning, children: texts_default.details.decide_in_tui.web });
  const [, KindIcon] = SIGNS[need.icon];
  return /* @__PURE__ */ a3("button", { class: `${key} ${isHanded ? "" : decide}`, type: "button", onClick: () => goOver({ ...to, view }), children: [
    /* @__PURE__ */ a3(KindIcon, {}),
    isHanded ? texts_default.architect.decides_button.web : name8
  ] });
}
function Tasks({ name: name8, tasks: tasks2, items: items2, canShow, onShow }) {
  if (tasks2.length === 0) return null;
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: name8 }),
    /* @__PURE__ */ a3("ul", { children: tasks2.map((task3) => {
      const item4 = items2.get(task3);
      const content6 = /* @__PURE__ */ a3($, { children: [
        item4 && /* @__PURE__ */ a3(Disc, { icon: item4.icon, isSmall: true }),
        /* @__PURE__ */ a3("span", { children: [
          /* @__PURE__ */ a3(TaskNumber, { task: task3 }),
          " ",
          item4?.title
        ] })
      ] });
      return /* @__PURE__ */ a3("li", { children: canShow(task3) ? /* @__PURE__ */ a3("button", { class: `${row4} ${opens} ${task}`, type: "button", onClick: () => onShow(task3), children: content6 }) : /* @__PURE__ */ a3("p", { class: `${row4} ${task}`, children: content6 }) }, task3);
    }) })
  ] });
}
function Text({ name: name8, blocks, note: note6 }) {
  if (blocks.length === 0 && !note6) return null;
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: name8 }),
    note6 && /* @__PURE__ */ a3("p", { class: `can-select ${note}`, children: note6 }),
    /* @__PURE__ */ a3(Markdown, { blocks })
  ] });
}
function Suggestions({ of }) {
  if (of.length === 0) return null;
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: texts_default.details.suggestions }),
    of.map(({ title: title12, details }, index) => /* @__PURE__ */ a3("div", { class: box4, children: [
      /* @__PURE__ */ a3("h3", { class: `can-select ${item}`, children: title12 }),
      /* @__PURE__ */ a3(Markdown, { blocks: details })
    ] }, index))
  ] });
}
function More({ details: { images: images4, model, group }, children }) {
  return /* @__PURE__ */ a3($, { children: [
    images4.length > 0 && /* @__PURE__ */ a3("section", { class: part, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: images4.length === 1 ? texts_default.task.image.web : texts_default.task.images }),
      /* @__PURE__ */ a3("ul", { children: images4.map((name8, index) => /* @__PURE__ */ a3("li", { class: "can-select", children: name8 }, index)) })
    ] }),
    model && /* @__PURE__ */ a3("section", { class: part, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: texts_default.details.model.web }),
      /* @__PURE__ */ a3("p", { class: "can-select", children: model })
    ] }),
    children,
    group?.text && /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.quiet}`, children: group.text })
  ] });
}
function useIsCut(text15) {
  const title12 = _2(null);
  const [isCut, setCut] = s2(false);
  d2(() => {
    const element = title12.current;
    if (!element) return;
    const measure = () => setCut(element.scrollHeight - element.clientHeight > parseFloat(getComputedStyle(element).lineHeight) / 2);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [text15]);
  return [title12, isCut];
}
var textsOf = ({ description, specification }) => JSON.stringify([description, specification]);
function useDetails(project2, task3, canRead, changing) {
  const [read4, setRead] = s2({ task: task3 });
  const [attempt, setAttempt] = s2(0);
  y2(() => {
    if (!canRead) return;
    return ask({ type: "read_task", project: project2, task: task3 }, (answer3) => setRead((last2) => {
      const { details, isNewer } = last2.task === task3 ? last2 : {};
      if (answer3?.type !== "task") {
        return { task: task3, details, isNewer, problem: (answer3 && problemIn(answer3)?.[1]) ?? NO_ANSWER4 };
      }
      const isChanged = !!details && textsOf(details) !== textsOf(answer3.details);
      return { task: task3, details: answer3.details, isNewer: isNewer || isChanged };
    }));
  }, [project2, task3, canRead, JSON.stringify(changing), attempt]);
  return [read4.task === task3 ? read4 : {}, () => setAttempt((last2) => last2 + 1)];
}

// src/failed.tsx
function FailedSheet(props) {
  const { frame: frame2, project: project2, place: place9, work: work2, failures, sections, isCurrent } = props;
  const [isCancelling, setCancelling] = s2(false);
  const open9 = failures?.find((one) => one.work === work2);
  const last2 = _2(void 0);
  if (open9) last2.current = open9;
  const failure = last2.current;
  const now2 = wordsOf(work2, sections);
  const { isSending, isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4 } = useDecision(props, !!open9, {
    stopped: texts_default.deciding.stopped_work.web,
    over: `This work does not wait for your decision any more.${now2 ? ` Its state now: ${now2}.` : ""}`,
    noAnswer: texts_default.connection.no_answer_try_again.web
  });
  if (!failure) {
    return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: "failed", name: texts_default.failed.title.web, actions: /* @__PURE__ */ a3("p", { role: "status", children: notice5 }), children: !notice5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.failed.not_here.web }) });
  }
  const about9 = { type: "work", id: work2 };
  const target = { project: project2.id, work: work2 };
  const retry = () => send4(about9, "Trying again", { type: "retry_work", ...target }, () => {
  });
  const cancel = () => send4(about9, "Cancelled", { type: "cancel_work", ...target }, () => {
  });
  const isAsking = isCurrent && !notice5 && isCancelling;
  const why2 = !isCurrent ? texts_default.deciding.not_connected.web : notice5 || (isCancelling ? `Cancel the work on ${nameOf4(failure)}? Its branch is kept.` : "");
  const buttons2 = isCancelling ? /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("button", { class: key, type: "button", disabled: isSending, onClick: () => setCancelling(false), children: texts_default.questions.no_keep }, "no"),
    /* @__PURE__ */ a3("button", { class: bad2, type: "button", disabled: !canSend, onClick: cancel, children: isSending ? texts_default.buttons.sending.web : texts_default.questions.yes_cancel }, "yes")
  ] }) : /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("button", { class: bad2, type: "button", disabled: !canSend, onClick: () => setCancelling(true), children: texts_default.buttons.cancel_work }, "cancel"),
    /* @__PURE__ */ a3("button", { class: go, type: "button", disabled: !canSend, onClick: retry, children: isSending ? texts_default.buttons.sending.web : texts_default.buttons.try_again }, "retry")
  ] });
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    /* @__PURE__ */ a3("p", { class: isAsking ? COLORS.bad : COLORS.quiet, role: "status", children: why2 }, "why"),
    !isOver2 && buttons2
  ] });
  return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: "failed", name: texts_default.failed.title.web, actions: actions2, children: [
    /* @__PURE__ */ a3("h1", { class: title2, children: /* @__PURE__ */ a3(WorkTitle, { title: failure.from, tasks: failure.tasks }) }),
    failure.reason.length > 0 ? /* @__PURE__ */ a3(Text, { name: texts_default.details.why_it_failed.web, blocks: failure.reason }) : /* @__PURE__ */ a3("section", { class: part, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: texts_default.details.why_it_failed.web }),
      /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.failed.no_reason.web })
    ] }),
    /* @__PURE__ */ a3(
      LastOutput,
      {
        above: { ...place9, project: project2.id, failure: work2 },
        work: work2,
        canRead: isCurrent && project2.state !== "stopped" && !!open9
      },
      work2
    )
  ] });
}
function nameOf4({ from, tasks: tasks2 }) {
  if (tasks2.length === 0) return `"${from}"`;
  return `${tasks2.length === 1 ? "task" : "tasks"} ${tasks2.join(", ")}`;
}

// src/columns.module.css
var columns2 = "columns_columns";
var column2 = "columns_column";
var lower = "columns_lower";
var coming = "columns_coming";
var gone2 = "columns_gone";
var below = "columns_below";
var rows = "columns_rows";
var up = "columns_up";
var wide2 = "columns_wide";

// src/file-tree.module.css
var tree = "file_tree_tree";
var row5 = "file_tree_row";
var folder = "file_tree_folder";
var near = "file_tree_near";
var far = "file_tree_far";
var sign3 = "file_tree_sign";
var next2 = "file_tree_next";
var name5 = "file_tree_name";
var start = "file_tree_start";
var end2 = "file_tree_end";
var mark2 = "file_tree_mark";

// src/search.ts
function lower2(text15) {
  const low2 = text15.toLowerCase();
  if (low2.length === text15.length) return low2;
  return Array.from(text15, (letter) => {
    const small6 = letter.toLowerCase();
    return small6.length === letter.length ? small6 : letter;
  }).join("");
}
var searchableOf = (files4) => files4.map(({ path: path3, shown = path3, kind: kind3 = "file" }, index) => ({ key: path3 === files4[index - 1]?.path ? `${path3}\0${index}` : path3, path: path3, shown, low: lower2(shown), nameAt: shown.lastIndexOf("/") + 1, kind: kind3 }));
var wordsIn = (text15) => lower2(text15).split(/\s+/).filter(Boolean);
var inName = ({ low: low2, nameAt }, word3) => low2.indexOf(word3, Math.max(0, nameAt - word3.length + 1));
function search(files4, words2) {
  const groups2 = words2.map(() => []);
  groups2.push([]);
  next: for (const file3 of files4) {
    let missing = 0;
    for (const word3 of words2) {
      if (inName(file3, word3) >= 0) continue;
      if (!file3.low.includes(word3)) continue next;
      missing += 1;
    }
    (groups2[missing][file3.low.length] ??= []).push(file3);
  }
  return groups2.flat(2);
}
function marksIn(file3, words2) {
  const ranges = words2.map((word3) => {
    const at5 = inName(file3, word3);
    const start2 = at5 >= 0 ? at5 : file3.low.indexOf(word3);
    return [start2, start2 + word3.length];
  });
  const marks = [];
  for (const [start2, end3] of ranges.sort(([one], [other2]) => one - other2)) {
    const last2 = marks.at(-1);
    if (last2 && start2 <= last2[1]) last2[1] = Math.max(last2[1], end3);
    else marks.push([start2, end3]);
  }
  return marks;
}
function piecesOf(text15, from, marks) {
  const pieces = [];
  let done2 = 0;
  const add3 = (end3, isMarked) => {
    if (end3 > done2) pieces.push({ text: text15.slice(done2, end3), isMarked });
    done2 = Math.max(done2, end3);
  };
  for (const [start2, end3] of marks) {
    add3(Math.min(text15.length, start2 - from), false);
    add3(Math.min(text15.length, end3 - from), true);
  }
  add3(text15.length, false);
  return pieces;
}

// src/file-tree.tsx
var ICONS = {
  folder: FolderIcon,
  file: FileIcon,
  link: LinkIcon,
  submodule: SubmoduleIcon
};
var WORDS = { link: ", symbolic link", submodule: ", submodule" };
var LOWEST = 44;
var REMS = 2.75;
var STEP = 10;
var AHEAD4 = 20;
var NEAR3 = 6;
var END = 12;
function useNearRows(scroller3, all7, rows5, stopAt, lowest = LOWEST, rems = REMS) {
  const [drawn, setDrawn] = s2({ height: lowest, first: 0, last: 2 * AHEAD4 });
  d2(() => {
    const element = scroller3.current;
    const look = () => {
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
      const height2 = Math.max(lowest, Math.round(rems * rem));
      const top5 = element.scrollTop - all7.current.offsetTop;
      const first6 = Math.floor(top5 / height2 / STEP) * STEP - AHEAD4;
      const last3 = Math.ceil((top5 + element.clientHeight) / height2 / STEP) * STEP + AHEAD4;
      setDrawn((now2) => now2.height === height2 && now2.first === first6 && now2.last === last3 ? now2 : { height: height2, first: first6, last: last3 });
    };
    look();
    const observer = new ResizeObserver(look);
    observer.observe(element);
    element.addEventListener("scroll", look, { passive: true });
    return () => {
      observer.disconnect();
      element.removeEventListener("scroll", look);
    };
  }, []);
  const { height, first: first5, last: last2 } = drawn;
  const near2 = rows5.slice(Math.max(0, first5), Math.max(0, last2)).map((row13, index) => ({ row: row13, at: Math.max(0, first5) + index }));
  if (rows5[stopAt] && !near2.some(({ at: at5 }) => at5 === stopAt)) near2.push({ row: rows5[stopAt], at: stopAt });
  return { height, near: near2 };
}
function FileTree({ project: project2, root, scroller: scroller3, folder: folder3, file: file3, isInstead, isActive, onFolder, onFile }) {
  const [paths, setPaths] = useKeptState(`folders ${project2}`, () => [], true);
  const open9 = A2(() => new Set(paths), [paths]);
  const rows5 = A2(() => rowsOf(root, open9), [root, open9]);
  const all7 = _2(null);
  const [stop5, setStop] = s2({ key: "", getsFocus: false });
  const stopAt = Math.max(0, rows5.findIndex(({ key: key2 }) => key2 === stop5.key));
  const { height, near: near2 } = useNearRows(scroller3, all7, rows5, stopAt);
  const goal = _2(isInstead ? file3 ?? folder3 : void 0);
  d2(() => {
    const path3 = goal.current;
    if (path3 === void 0) return;
    goal.current = void 0;
    const index = rows5.findIndex((row13) => row13.path === path3 || row13.path.startsWith(`${path3}/`));
    if (index < 0) return;
    setStop({ key: rows5[index].key, getsFocus: false });
    scroller3.current.scrollTop = index * height - scroller3.current.clientHeight / 4;
  }, [rows5]);
  d2(() => {
    const next3 = unfold(root, open9, file3 === void 0 ? folder3 ?? "" : parentOf(file3));
    if (!next3) return;
    goal.current = file3 ?? folder3;
    setPaths([...next3]);
  }, [root, folder3, file3]);
  const lastFile = _2(file3);
  d2(() => {
    const last2 = lastFile.current;
    lastFile.current = file3;
    if (last2 === void 0 || file3 !== void 0) return;
    const isFree4 = !document.activeElement?.closest("nav, dialog");
    setStop({ key: last2, getsFocus: isActive && isFree4 });
  }, [file3]);
  d2(() => {
    if (!stop5.getsFocus) return;
    const row13 = all7.current.querySelector('[tabindex="0"]');
    row13?.focus({ preventScroll: true });
    row13?.scrollIntoView({ block: "nearest" });
  }, [stop5]);
  const press = (row13) => {
    if (row13.kind !== "folder") return onFile(row13.path);
    setPaths([...toggle(open9, row13)]);
    onFolder(row13.isOpen ? row13.parent : row13.path);
  };
  const goTo2 = (index) => {
    const row13 = rows5[index];
    if (row13) setStop({ key: row13.key, getsFocus: true });
  };
  const onKeyDown = (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const row13 = rows5[stopAt];
    if (!row13) return;
    const isFolder = row13.kind === "folder";
    switch (event.key) {
      case "ArrowDown":
        goTo2(stopAt + 1);
        break;
      case "ArrowUp":
        goTo2(stopAt - 1);
        break;
      case "Home":
        goTo2(0);
        break;
      case "End":
        goTo2(rows5.length - 1);
        break;
      case "ArrowRight":
        if (isFolder && row13.isOpen) goTo2(stopAt + 1);
        else if (isFolder) press(row13);
        break;
      case "ArrowLeft":
        if (row13.isOpen) press(row13);
        else goTo2(rows5.findIndex(({ path: path3 }) => path3 === row13.parent));
        break;
      case "Enter":
      case " ":
        press(row13);
        break;
      default:
        return;
    }
    event.preventDefault();
  };
  return /* @__PURE__ */ a3(
    "div",
    {
      ref: all7,
      class: tree,
      role: "tree",
      "aria-label": texts_default.places.files.web,
      style: { height: `${rows5.length * height}px` },
      onKeyDown,
      onFocusIn: ({ target }) => {
        const row13 = target instanceof HTMLElement ? rows5[Number(target.dataset.at)] : void 0;
        if (row13 && row13.key !== stop5.key) setStop({ key: row13.key, getsFocus: false });
      },
      children: near2.map(({ row: row13, at: at5 }) => /* @__PURE__ */ a3(FileRow, { ...{ row: row13, at: at5, height }, isStop: at5 === stopAt, onPress: () => press(row13) }, row13.key))
    }
  );
}
function FileRow({ row: row13, at: at5, height, isStop, isSelected, onPress }) {
  const { name: name8, level, position, count: count7, kind: kind3 } = row13;
  const isInColumn = isSelected !== void 0;
  const isFolder = kind3 === "folder";
  const KindIcon = ICONS[kind3];
  const above5 = level - 1;
  return /* @__PURE__ */ a3(
    "div",
    {
      class: `${row5} ${isFolder ? folder : ""}`,
      role: "treeitem",
      tabIndex: isStop ? 0 : -1,
      "aria-label": `${name8}${WORDS[kind3] ?? ""}`,
      "aria-level": level,
      "aria-posinset": position,
      "aria-setsize": count7,
      "aria-expanded": isFolder ? isSelected ?? row13.isOpen : void 0,
      "aria-selected": isSelected,
      "data-at": at5,
      style: { top: `${at5 * height}px`, height: `${height}px` },
      onClick: onPress,
      children: [
        above5 > 0 && /* @__PURE__ */ a3("span", { class: near, style: { "--levels": Math.min(above5, NEAR3) } }),
        above5 > NEAR3 && /* @__PURE__ */ a3("span", { class: far, style: { "--levels": above5 - NEAR3 } }),
        !isInColumn && /* @__PURE__ */ a3("span", { class: sign3, children: isFolder ? "›" : "" }),
        /* @__PURE__ */ a3(KindIcon, {}),
        /* @__PURE__ */ a3(ShortName, { name: name8 }),
        isInColumn && isFolder && /* @__PURE__ */ a3("span", { class: next2, children: "›" })
      ]
    }
  );
}
function ShortName({ name: name8, marks = [], from = 0 }) {
  const letters = [...name8];
  const start2 = letters.length > 2 * END ? letters.slice(0, -END).join("") : name8;
  return /* @__PURE__ */ a3("span", { class: name5, children: [
    /* @__PURE__ */ a3("span", { class: start, children: draw2(start2, from, marks) }),
    start2 !== name8 && /* @__PURE__ */ a3("span", { class: end2, children: draw2(name8.slice(start2.length), from + start2.length, marks) })
  ] });
}
var draw2 = (text15, from, marks) => marks.length === 0 ? text15 : piecesOf(text15, from, marks).map(({ text: text16, isMarked }) => isMarked ? /* @__PURE__ */ a3("mark", { class: mark2, children: text16 }) : text16);

// src/media.ts
var WIDE = "(min-width: 640px)";
var LARGE = `${WIDE} and (min-height: 501px)`;
function useMedia(query) {
  const [isTrue, setTrue] = s2(() => matchMedia(query).matches);
  d2(() => {
    const media = matchMedia(query);
    const update = () => setTrue(media.matches);
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);
  return isTrue;
}

// src/columns.tsx
function Columns(props) {
  const { project: project2, columns: columns3, file: file3, isActive, isWide, isCovered, onFolder, onFile, before: before4, after: after2 } = props;
  const list9 = _2(null);
  const [, drawAgain] = s2(0);
  const goal = _2(void 0);
  const focus = (next3) => {
    goal.current = next3;
    drawAgain((last3) => last3 + 1);
  };
  const hasFinger = useMedia("(any-pointer: coarse)");
  const last2 = columns3.at(-1);
  const path3 = last2.folder.path;
  const shown = _2({ columns: columns3, isFirst: true });
  if (shown.current.columns !== columns3) {
    const before5 = shown.current.columns.at(-1);
    const isAbove = before5.folder.path !== path3 && (path3 === "" || before5.folder.path.startsWith(`${path3}/`));
    const gone6 = isAbove && !isWide && isActive && !isCovered && mayMove() ? before5 : void 0;
    shown.current = { columns: columns3, isFirst: false, gone: gone6 };
  }
  const { gone: gone5, isFirst: isFirst2 } = shown.current;
  const wasDrawn = _2(false);
  d2(() => {
    if (!isWide) return;
    const element = list9.current;
    const toEnd = (behavior) => element.scrollTo({ left: element.scrollWidth, behavior });
    toEnd(wasDrawn.current && !isCalm() ? "smooth" : "instant");
    wasDrawn.current = true;
    let width = element.clientWidth;
    const observer = new ResizeObserver(() => {
      if (element.clientWidth === width) return;
      width = element.clientWidth;
      toEnd("instant");
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [path3, isWide]);
  const lastFile = _2(file3);
  d2(() => {
    const before5 = lastFile.current;
    lastFile.current = file3;
    if (before5 === void 0 || file3 !== void 0 || !isActive || document.activeElement !== document.body) return;
    focus({ folder: parentOf(before5), row: before5 });
  }, [file3]);
  const open9 = (row13, isKey) => {
    if (row13.kind !== "folder") return onFile(row13.path);
    if (isKey || !isWide) focus({ folder: row13.path });
    onFolder(row13.path);
  };
  const leave = (index, isKey) => {
    const above5 = columns3[index - 1];
    if (!above5) return;
    focus({ folder: above5.folder.path, row: columns3[index].folder.path });
    if (!isKey || !isWide) onFolder(above5.folder.path);
  };
  const all7 = gone5 ? [...columns3, gone5] : columns3;
  return /* @__PURE__ */ a3("div", { ref: list9, class: `${columns2} ${isWide ? wide2 : ""}`, inert: isCovered, "data-yields": true, children: all7.map((column4, index) => /* @__PURE__ */ a3(
    ColumnPart,
    {
      ...{ project: project2, column: column4, goal },
      comes: !isFirst2 && !isWide && isActive && mayMove(),
      isGone: column4 === gone5,
      isBelow: !isWide && column4 !== last2 && column4 !== gone5,
      hasWayUp: index > 0 && (!isWide || hasFinger),
      onOpen: open9,
      onLeave: (isKey) => leave(index, isKey),
      onGone: () => {
        shown.current.gone = void 0;
        drawAgain((last3) => last3 + 1);
      },
      before: column4 === last2 && before4,
      after: index === 0 && after2
    },
    `/${column4.folder.path}`
  )) });
}
function ColumnPart(props) {
  const { project: project2, column: column4, goal, isGone, isBelow, hasWayUp, onOpen, onLeave, onGone, before: before4, after: after2 } = props;
  const { folder: folder3, name: name8, selected: selected3 } = column4;
  const [comes] = s2(props.comes);
  const scroller3 = _2(null);
  const all7 = _2(null);
  const rows5 = A2(() => rowsIn(folder3), [folder3]);
  const selectedAt = selected3 === void 0 ? -1 : rows5.findIndex(({ path: path3 }) => path3 === selected3);
  const [stop5, setStop] = s2({ getsFocus: false });
  const found2 = rows5.findIndex(({ key: key2 }) => key2 === stop5.key);
  const stopAt = found2 >= 0 ? found2 : Math.max(0, selectedAt);
  const { height, near: near2 } = useNearRows(scroller3, all7, rows5, stopAt);
  d2(() => {
    if (selectedAt < 0) return;
    setStop({ key: rows5[selectedAt].key, getsFocus: false });
    const element = scroller3.current;
    const top5 = selectedAt * height;
    const end3 = top5 + height + all7.current.offsetTop + parseFloat(getComputedStyle(element).paddingBottom);
    if (top5 >= element.scrollTop && end3 <= element.scrollTop + element.clientHeight) return;
    element.scrollTop = top5 - element.clientHeight / 4;
  }, [selected3]);
  useKeptScroll(scroller3, `column ${project2} ${folder3.path}`);
  d2(() => {
    if (isGone || goal.current?.folder !== folder3.path) return;
    const { row: row13 } = goal.current;
    goal.current = void 0;
    setStop({ key: row13 ?? rows5[selectedAt]?.key ?? rows5[0]?.key, getsFocus: true });
  });
  d2(() => {
    if (!stop5.getsFocus) return;
    const row13 = all7.current.querySelector('[tabindex="0"]');
    row13?.focus({ preventScroll: true });
    row13?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [stop5]);
  const goTo2 = (index) => {
    const row13 = rows5[index];
    if (row13) setStop({ key: row13.key, getsFocus: true });
  };
  const onKeyDown = (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const row13 = rows5[stopAt];
    if (!row13) return;
    switch (event.key) {
      case "ArrowDown":
        goTo2(stopAt + 1);
        break;
      case "ArrowUp":
        goTo2(stopAt - 1);
        break;
      case "Home":
        goTo2(0);
        break;
      case "End":
        goTo2(rows5.length - 1);
        break;
      case "ArrowRight":
        if (row13.kind === "folder") onOpen(row13, true);
        break;
      case "ArrowLeft":
        onLeave(true);
        break;
      case "Enter":
      case " ":
        onOpen(row13, true);
        break;
      default:
        return;
    }
    event.preventDefault();
  };
  const looks = [column2, comes && coming, isGone && gone2, isBelow && below, hasWayUp && lower];
  return /* @__PURE__ */ a3(
    "div",
    {
      ref: scroller3,
      class: looks.filter(Boolean).join(" "),
      inert: isBelow || isGone,
      onAnimationEnd: ({ target, currentTarget }) => isGone && target === currentTarget && onGone(),
      children: [
        hasWayUp && /* @__PURE__ */ a3("button", { class: up, type: "button", "aria-label": `Up from ${name8}`, onClick: () => onLeave(false), children: [
          /* @__PURE__ */ a3(BackIcon, {}),
          /* @__PURE__ */ a3(ShortName, { name: name8 })
        ] }),
        before4,
        /* @__PURE__ */ a3(
          "div",
          {
            ref: all7,
            class: rows,
            role: "tree",
            "aria-label": name8 || texts_default.places.files.web,
            style: { height: `${rows5.length * height}px` },
            onKeyDown,
            onFocusIn: ({ target }) => {
              const row13 = target instanceof HTMLElement ? rows5[Number(target.dataset.at)] : void 0;
              if (row13 && row13.key !== stop5.key) setStop({ key: row13.key, getsFocus: false });
            },
            children: near2.map(({ row: row13, at: at5 }) => /* @__PURE__ */ a3(
              FileRow,
              {
                ...{ row: row13, at: at5, height },
                isStop: at5 === stopAt,
                isSelected: at5 === selectedAt,
                onPress: () => onOpen(row13, false)
              },
              row13.key
            ))
          }
        ),
        after2
      ]
    }
  );
}

// src/file-content.module.css
var choice = "file_content_choice";
var document2 = "file_content_document";
var picture = "file_content_picture";
var ask2 = "file_content_ask";

// src/files.module.css
var page4 = "files_page";
var tools = "files_tools";
var withField = "files_withField";
var word2 = "files_word";
var file2 = "files_file";
var names2 = "files_names";
var ask3 = "files_ask";
var middle = "files_middle";
var wide3 = "files_wide";
var beside = "files_beside";
var pane = "files_pane";
var list3 = "files_list";
var results = "files_results";
var content3 = "files_content";
var lines2 = "files_lines";
var coming2 = "files_coming";
var hint = "files_hint";
var problem4 = "files_problem";
var about4 = "files_about";
var line3 = "files_line";
var at3 = "files_at";

// src/file-content.tsx
var KB = 1e3;
function sizeOf(bytes) {
  if (bytes < KB) return `${bytes} ${bytes === 1 ? "byte" : "bytes"}`;
  const [size2, unit] = bytes < KB * KB ? [bytes / KB, "kB"] : [bytes / KB / KB, "MB"];
  return `${size2.toLocaleString("en", { maximumFractionDigits: 1 })} ${unit}`;
}
function FileContent({ project: project2, path: path3, view, line: line9, lastLine, isFromReview, file: file3, onBack, onAsk }) {
  const { content: content6, size: size2, commit } = file3;
  const [chosen3, choose] = useKeptState(
    // Only the source has lines, whatever was chosen for the whole file.
    `source ${project2} ${path3}${line9 === void 0 ? "" : `:${line9}`}`,
    () => null,
    line9 === void 0
  );
  const here2 = { project: project2, path: path3, view, commit, line: line9, lastLine, isFromReview };
  if (content6.type === "text" && content6.lines.length > 0) {
    const { lines: lines5, drawn } = content6;
    const source = /* @__PURE__ */ a3(CodeLines, { lines: lines5, first: line9, last: lastLine ?? line9, onAsk });
    if (!drawn) return source;
    const isMarkdown = drawn.type === "markdown";
    const isSource = chosen3 ?? (line9 !== void 0 || !isMarkdown);
    const button8 = (name8, isForSource) => /* @__PURE__ */ a3(
      "button",
      {
        class: link5,
        type: "button",
        "aria-pressed": isSource === isForSource,
        onClick: () => choose(isForSource),
        children: name8
      }
    );
    return /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("div", { class: `${switch2} ${choice}`, role: "group", "aria-label": texts_default.files.how_to_show.web, children: [
        isMarkdown ? button8(texts_default.files.formatted_button.web, false) : button8(texts_default.files.picture_button.web, false),
        button8(texts_default.files.source_button.web, true)
      ] }),
      isSource ? source : drawn.type === "markdown" ? /* @__PURE__ */ a3("div", { class: document2, children: /* @__PURE__ */ a3(Markdown, { blocks: drawn.blocks, file: here2 }) }) : /* @__PURE__ */ a3(WholePicture, { here: here2, size: size2 })
    ] });
  }
  if (content6.type === "image") return /* @__PURE__ */ a3(WholePicture, { here: here2, size: size2 });
  return /* @__PURE__ */ a3("div", { class: about4, children: [
    /* @__PURE__ */ a3("p", { children: sentenceOf(content6) }),
    size2 !== null && content6.type !== "text" && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: sizeOf(size2) }),
    content6.type === "missing" && /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: onBack, children: texts_default.files.show_all_button.web })
  ] });
}
function WholePicture({ here: here2, size: size2 }) {
  return /* @__PURE__ */ a3("div", { class: picture, children: [
    /* @__PURE__ */ a3(FilePicture, { here: here2, path: here2.path, name: nameIn(here2.path) }),
    size2 !== null && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: sizeOf(size2) })
  ] });
}
function sentenceOf(content6) {
  switch (content6.type) {
    case "text":
      return texts_default.files.empty_file.web;
    case "too_large":
      return texts_default.files.too_large.web;
    case "binary":
      return texts_default.files.binary.web;
    case "link":
      return /* @__PURE__ */ a3($, { children: [
        "This is a symbolic link to ",
        /* @__PURE__ */ a3("code", { children: content6.target }),
        "."
      ] });
    case "submodule":
      return /* @__PURE__ */ a3($, { children: [
        "This is a submodule at the commit ",
        /* @__PURE__ */ a3("code", { children: content6.commit }),
        "."
      ] });
    case "missing":
      return texts_default.files.missing.web;
  }
}
var FRAMES = 5;
function showLine(line9) {
  const list9 = line9.closest("[data-files]");
  const [inner, outer] = [line9.getBoundingClientRect(), list9.getBoundingClientRect()];
  list9.scrollTop += inner.top - outer.top - (outer.height - inner.height) / 2;
  return list9;
}
function CodeLines({ lines: lines5, first: first5 = NaN, last: last2 = NaN, onAsk }) {
  const goal = Math.min(first5, lines5.length);
  const { starts, end: end3, isComplete } = useParts(lines5.length, Math.ceil(goal / PART) || 1);
  const all7 = _2(null);
  d2(() => {
    const line9 = all7.current.querySelector(`[data-line="${goal}"]`);
    if (!line9) return;
    const list9 = showLine(line9);
    const { scrollTop } = list9;
    let left5 = FRAMES;
    const again2 = () => {
      if (left5 === FRAMES && list9.scrollTop !== scrollTop) return;
      showLine(line9);
      left5 -= 1;
      if (left5 > 0) frame2 = requestAnimationFrame(again2);
    };
    let frame2 = requestAnimationFrame(again2);
    return () => cancelAnimationFrame(frame2);
  }, []);
  const [chosen3, choose] = s2();
  const marked = chosen3 && lines5[chosen3.number - 1]?.text === chosen3.text ? chosen3.number : void 0;
  const presses = usePresses((target) => {
    const line9 = target instanceof Element ? target.closest("[data-line]") : null;
    const number5 = Number(line9?.dataset.line);
    choose(line9 && number5 !== marked ? { number: number5, text: lines5[number5 - 1].text } : void 0);
  });
  d2(() => {
    if (marked === void 0) return;
    all7.current.querySelector(`[data-line="${marked}"]`)?.scrollIntoView({ block: "nearest" });
  }, [marked]);
  y2(() => {
    if (marked === void 0) return;
    const leave = ({ target }) => {
      if (!all7.current.contains(target)) choose(void 0);
    };
    document.addEventListener("click", leave);
    return () => document.removeEventListener("click", leave);
  }, [marked]);
  return /* @__PURE__ */ a3("div", { ref: all7, children: [
    /* @__PURE__ */ a3(
      "div",
      {
        class: `${lines} ${lines2}`,
        style: { "--digits": Math.max(2, `${lines5.length}`.length) },
        "data-file": true,
        ...presses,
        children: [
          starts.map((start2) => /* @__PURE__ */ a3(
            CodePart,
            {
              ...{ lines: lines5, start: start2 },
              ...first5 <= start2 + PART && last2 > start2 ? { first: first5, last: last2 } : NO_LINES,
              marked: marked !== void 0 && marked > start2 && marked <= start2 + PART ? marked : void 0
            },
            start2
          )),
          !isComplete && /* @__PURE__ */ a3("div", { ref: end3, class: end, children: texts_default.files.more_lines.web })
        ]
      }
    ),
    marked !== void 0 && /* @__PURE__ */ a3(
      "button",
      {
        class: `${key} ${ask2}`,
        type: "button",
        onClick: () => {
          choose(void 0);
          onAsk(marked);
        },
        children: [
          "Ask the planner about line ",
          marked
        ]
      }
    )
  ] });
}
var NO_LINES = { first: 0, last: 0 };
var CodePart = class extends x {
  shouldComponentUpdate({ lines: lines5, first: first5, last: last2, marked }) {
    const now2 = this.props;
    return lines5 !== now2.lines || first5 !== now2.first || last2 !== now2.last || marked !== now2.marked;
  }
  render({ lines: lines5, start: start2, first: first5, last: last2, marked }) {
    return /* @__PURE__ */ a3("div", { class: part4, children: lines5.slice(start2, start2 + PART).map(({ text: text15, looks }, index) => {
      const number5 = start2 + index + 1;
      return /* @__PURE__ */ a3(
        "div",
        {
          class: line3,
          role: "button",
          tabIndex: number5 === 1 ? 0 : -1,
          "aria-pressed": number5 === marked,
          "data-line": number5,
          "data-marked": number5 >= first5 && number5 <= last2 ? "" : void 0,
          children: [
            /* @__PURE__ */ a3("span", { class: `${at} ${at3}`, children: number5 }),
            /* @__PURE__ */ a3("span", { class: `can-select ${code4}`, style: indentOf(text15), children: text15 === "" ? /* @__PURE__ */ a3("br", {}) : looks ? drawCode(text15, looks) : text15 })
          ]
        },
        number5
      );
    }) });
  }
};

// src/found-files.module.css
var field = "found_files_field";
var input = "found_files_input";
var clear = "found_files_clear";
var found = "found_files_found";
var row6 = "found_files_row";
var names3 = "found_files_names";
var folder2 = "found_files_folder";
var hint2 = "found_files_hint";

// src/found-files.tsx
var LOWEST2 = 56;
var REMS2 = 3.5;
function SearchField({ field: field3, text: text15, onChange, onDown, onEnter }) {
  const onKeyDown = (event) => {
    if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === "Escape") onChange("");
    else if (event.key === "ArrowDown") onDown();
    else if (event.key === "Enter") onEnter();
    else return;
    event.preventDefault();
  };
  return /* @__PURE__ */ a3("div", { class: field, children: [
    /* @__PURE__ */ a3(SearchIcon, {}),
    /* @__PURE__ */ a3(
      "input",
      {
        ref: field3,
        class: input,
        type: "text",
        role: "searchbox",
        "aria-label": texts_default.files.find_button.web,
        placeholder: texts_default.files.find_button.web,
        value: text15,
        autocomplete: "off",
        autocapitalize: "none",
        autocorrect: "off",
        spellcheck: false,
        enterkeyhint: "go",
        onInput: (event) => onChange(event.currentTarget.value),
        onKeyDown
      }
    ),
    text15 !== "" && /* @__PURE__ */ a3(
      "button",
      {
        class: clear,
        type: "button",
        "aria-label": texts_default.files.clear_button.web,
        onMouseDown: (event) => event.preventDefault(),
        onClick: (event) => {
          onChange("");
          if (event.detail === 0) field3.current?.focus();
        },
        children: /* @__PURE__ */ a3(CrossIcon, {})
      }
    )
  ] });
}
function FoundFiles({ files: files4, leftOut, text: text15, field: field3, scroller: scroller3, file: file3, isActive, onFile, onClear }) {
  const searchable = A2(() => searchableOf(files4), [files4]);
  const words2 = A2(() => wordsIn(text15), [text15]);
  const found2 = A2(() => search(searchable, words2), [searchable, words2]);
  const all7 = _2(null);
  const [stop5, setStop] = s2({ key: "", getsFocus: false });
  const stopAt = Math.max(0, found2.findIndex(({ key: key2 }) => key2 === stop5.key));
  const { height, near: near2 } = useNearRows(scroller3, all7, found2, stopAt, LOWEST2, REMS2);
  const lastText = _2(text15);
  d2(() => {
    if (lastText.current === text15) return;
    lastText.current = text15;
    setStop({ key: "", getsFocus: false });
    scroller3.current.scrollTop = 0;
  }, [text15]);
  const lastFile = _2(file3);
  d2(() => {
    const last2 = lastFile.current;
    lastFile.current = file3;
    if (last2 === void 0 || file3 !== void 0) return;
    setStop({ key: last2, getsFocus: isActive && document.activeElement === document.body });
  }, [file3]);
  d2(() => {
    if (!stop5.getsFocus) return;
    const row13 = all7.current.querySelector('[tabindex="0"]');
    row13?.focus({ preventScroll: true });
    row13?.scrollIntoView({ block: "nearest" });
  }, [stop5]);
  const goTo2 = (index) => {
    const next3 = found2[index];
    if (next3) setStop({ key: next3.key, getsFocus: true });
  };
  const onKeyDown = (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === "ArrowDown") goTo2(stopAt + 1);
    else if (event.key === "ArrowUp" && stopAt === 0) field3.current?.focus();
    else if (event.key === "ArrowUp") goTo2(stopAt - 1);
    else if (event.key === "Home") goTo2(0);
    else if (event.key === "End") goTo2(found2.length - 1);
    else if (event.key === "Escape") {
      field3.current?.focus();
      onClear();
    } else return;
    event.preventDefault();
  };
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(
      "div",
      {
        ref: all7,
        class: found,
        role: "list",
        "aria-label": texts_default.files.found.web,
        style: { height: `${found2.length * height}px` },
        onKeyDown,
        children: near2.map(({ row: row13, at: at5 }) => /* @__PURE__ */ a3("div", { role: "listitem", "aria-posinset": at5 + 1, "aria-setsize": found2.length, children: /* @__PURE__ */ a3(
          Result,
          {
            file: row13,
            marks: marksIn(row13, words2),
            top: at5 * height,
            height,
            isStop: at5 === stopAt,
            isOpen: row13.path === file3,
            onFocus: () => row13.key !== stop5.key && setStop({ key: row13.key, getsFocus: false }),
            onPress: () => onFile(row13.path)
          }
        ) }, row13.key))
      }
    ),
    /* @__PURE__ */ a3("div", { role: "status", children: [
      found2.length === 0 && /* @__PURE__ */ a3("p", { class: hint2, children: texts_default.files.nothing_found.web }),
      leftOut > 0 && /* @__PURE__ */ a3("p", { class: hint2, children: [
        "The list of files is incomplete: ",
        leftOut.toLocaleString("en"),
        " more",
        " ",
        leftOut === 1 ? "file was" : "files were",
        " not searched."
      ] })
    ] })
  ] });
}
function Result(props) {
  const { file: { shown, nameAt, kind: kind3 }, marks, top: top5, height, isStop, isOpen: isOpen2, onFocus, onPress } = props;
  const KindIcon = ICONS[kind3];
  const [name8, folder3] = [shown.slice(nameAt), shown.slice(0, Math.max(0, nameAt - 1))];
  return /* @__PURE__ */ a3(
    "button",
    {
      class: row6,
      type: "button",
      tabIndex: isStop ? 0 : -1,
      "aria-current": isOpen2 ? "true" : void 0,
      "aria-label": `${name8}${WORDS[kind3] ?? ""}${folder3 && `, in ${folder3}`}`,
      style: { top: `${top5}px`, height: `${height}px` },
      onFocus,
      onClick: onPress,
      children: [
        /* @__PURE__ */ a3(KindIcon, {}),
        /* @__PURE__ */ a3("span", { class: names3, children: [
          /* @__PURE__ */ a3(ShortName, { name: name8, marks, from: nameAt }),
          folder3 && /* @__PURE__ */ a3("span", { class: folder2, children: /* @__PURE__ */ a3(ShortName, { name: folder3, marks }) })
        ] })
      ]
    }
  );
}

// src/to-architect.ts
var PREFIX2 = /^@architect[,:;.!?]*(?!\S)\s*/i;
function questionIn(text15) {
  const all7 = text15.trim();
  const prefix = PREFIX2.exec(all7)?.[0];
  return prefix === void 0 ? void 0 : all7.slice(prefix.length);
}
var saidIn = (text15) => questionIn(text15) ?? text15;
function refusalOf(text15, architect7, isAsked) {
  const question2 = questionIn(text15);
  if (question2 === void 0 || !architect7) return void 0;
  if (!architect7.is_there) return sentence(architect7.not_set_up);
  if (!question2) return sentence(architect7.no_question);
  return isAsked ? sentence(architect7.still_asked) : void 0;
}
var sentence = (text15) => `${text15.charAt(0).toUpperCase()}${text15.slice(1)}.`;

// src/arrived.ts
var areSame = (some2, others2) => some2.length === others2.length && some2.every(({ name: name8 }, index) => name8 === others2[index].name);
var contentOf2 = ({ text: text15 }) => ({ said: saidIn(text15), isQuestion: questionIn(text15) !== void 0 });
function sortOut(messages, told) {
  let left5 = told;
  const arrived = [];
  const isSame3 = (one, other2) => {
    const [some2, others2] = [contentOf2(one), contentOf2(other2)];
    return some2.said === others2.said && some2.isQuestion === others2.isQuestion && areSame(one.images, other2.images);
  };
  const order = [...told].sort((a4, b) => Number(a4.phase === "unknown") - Number(b.phase === "unknown"));
  for (const { key: key2 } of order) {
    const one = left5.find((one2) => one2.key === key2);
    if (!one || one.phase === "failed" || one.phase === "waiting") continue;
    const { said: said2, isQuestion: isQuestion2 } = contentOf2(one);
    const found2 = messages.find(({ id, source, for_architect, images: images4 }) => id > one.after && source === said2 && !!for_architect === isQuestion2 && areSame(images4, one.images));
    if (!found2) continue;
    arrived.push([one, found2]);
    left5 = left5.filter((other2) => other2 !== one).map((other2) => isSame3(other2, one) ? { ...other2, after: Math.max(other2.after, found2.id) } : other2);
  }
  return { left: left5, arrived };
}
var TITLE = 80;
function titleOf({ text: text15, images: images4 }) {
  const line9 = saidIn(text15).split("\n").map((line10) => line10.trim()).find(Boolean);
  if (!line9) return images4[0]?.name ?? "";
  const letters = [...line9];
  return letters.length > TITLE ? `${letters.slice(0, TITLE).join("").trimEnd()}…` : line9;
}
function foundIdeas(ideas, told) {
  const found2 = [];
  for (const one of told) {
    if (one.phase !== "unknown") continue;
    const isFree4 = (id) => id > one.after && !found2.some(([, other2]) => other2 === id);
    const title12 = titleOf(one);
    const ids = ideas.filter((idea) => idea.title === title12 && isFree4(idea.id)).map(({ id }) => id);
    if (ids.length > 0) found2.push([one, Math.min(...ids)]);
  }
  return found2;
}
var notIn = (messages, told) => sortOut(messages, told).left;

// src/shrink.ts
var LONGEST4 = 2576;
var SMALL = 2 * 1024 * 1024;
var QUALITY = 0.85;
var LARGEST = 10 * 1024 * 1024;
function kindOf3(bytes) {
  const text15 = String.fromCharCode(...bytes.subarray(0, 12));
  if (text15.startsWith("PNG\r\n\n")) return "png";
  if (text15.startsWith("ÿØÿ")) return "jpeg";
  if (/^GIF8[79]a/.test(text15)) return "gif";
  return /^RIFF[^]{4}WEBP/.test(text15) ? "webp" : "other";
}
function sizeFor(kind3, { width, height }, bytes) {
  if (kind3 === "gif") return void 0;
  const part6 = Math.min(1, LONGEST4 / Math.max(width, height));
  if ((kind3 === "png" || kind3 === "webp") && part6 === 1 && bytes < SMALL) return void 0;
  const scaled = (length) => Math.max(1, Math.round(length * part6));
  return { width: scaled(width), height: scaled(height) };
}
var Unusable = class extends Error {
};
async function shrink(file3) {
  let bytes;
  try {
    bytes = await file3.arrayBuffer();
  } catch {
    throw new Unusable(`${file3.name} cannot be read. Add it again.`);
  }
  const kind3 = kindOf3(new Uint8Array(bytes));
  const blob = new Blob([bytes], { type: kind3 === "other" ? file3.type : `image/${kind3}` });
  const address = URL.createObjectURL(blob);
  try {
    const image5 = await open6(address);
    const size2 = sizeFor(kind3, { width: image5.naturalWidth, height: image5.naturalHeight }, blob.size);
    const result3 = size2 ? await encode2(image5, size2) : blob;
    if (result3.size <= LARGEST) return result3;
  } catch {
    throw new Unusable(`${file3.name} cannot be opened here. Save it as JPEG or PNG and add it again.`);
  } finally {
    URL.revokeObjectURL(address);
  }
  throw new Unusable(`${file3.name} is larger than 10 MB. Make it smaller first.`);
}
function open6(address) {
  const image5 = new Image();
  return new Promise((resolve, reject2) => {
    image5.onload = () => image5.naturalWidth > 0 ? resolve(image5) : reject2(new Error("it has no size"));
    image5.onerror = () => reject2(new Error("the browser does not know it"));
    image5.src = address;
  });
}
async function encode2(image5, { width, height }) {
  const canvas = document.createElement("canvas");
  Object.assign(canvas, { width, height });
  const context = canvas.getContext("2d");
  context.fillStyle = "#ffffff";
  context.fillRect(0, 0, width, height);
  context.imageSmoothingQuality = "high";
  context.drawImage(image5, 0, 0, width, height);
  const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/jpeg", QUALITY));
  canvas.width = canvas.height = 0;
  if (!blob) throw new Error("the image could not be encoded");
  return blob;
}

// src/outbox.ts
var MOST2 = 10;
var TOO_MANY = `A message has room for ${MOST2} images, so the others were left out.`;
var placeOf2 = (project2, to) => to === "planner" ? { project: project2, isPlanner: true } : { project: project2, isIdeas: true, idea: to };
function requestOf(project2, to, text15, images4) {
  if (to === "planner") return { type: "tell_planner", project: project2, text: text15, images: images4 };
  if (to === "new") return { type: "start_idea", project: project2, text: text15, images: images4 };
  return { type: "tell_idea", project: project2, idea: to, text: text15, images: images4 };
}
var Outbox = class extends Store {
  constructor(project2, to) {
    super();
    this.project = project2;
    this.to = to;
    this.place = placeOf2(project2, to);
    const draft = readDraft(this.place);
    if (!draft) return;
    this.text = draft.text;
    this.images = draft.images ?? [];
    this.told = draft.told.map(({ images: images4 = [], ...one }) => {
      if (one.phase === "sending") return { ...one, images: images4, phase: "unknown" };
      if (one.phase !== "waiting") return { ...one, images: images4 };
      return { ...one, images: images4, phase: "failed", problem: texts_default2.conversation.closed_before_sending.web };
    });
    void this.restore();
  }
  project;
  to;
  text = "";
  /** The images for the next message. */
  images = [];
  /** What went wrong with images, for the user. */
  problem = "";
  told = [];
  /** Something was put into the text elsewhere, so the user goes on writing here. */
  wantsFocus = false;
  /** The idea that has begun with a message from here, until the page has opened it. */
  begun;
  place;
  /** One after the other, so that they arrive in their order. */
  queue = Promise.resolve();
  /** The same for making images smaller, because a large photo needs much memory. */
  preparing = Promise.resolve();
  /** Whether all images can be sent. */
  get isReady() {
    return this.images.every(({ key: key2 }) => urlOf(key2));
  }
  get isTooLong() {
    return tooLongBy(requestOf(this.project, this.to, this.text.trim(), Array(MOST2).fill("0".repeat(64)))) > 0;
  }
  /** Whether there is something that only this device has. */
  get hasUnsent() {
    return !!this.text.trim() || this.images.length > 0 || this.told.some(({ phase }) => phase !== "sent");
  }
  write(text15) {
    this.text = text15;
    this.keep();
  }
  /** Puts a file, or a line such as `src/orders.rs:12`, behind what the user has written. */
  mention(place9) {
    this.wantsFocus = true;
    this.write(withCode(this.text, place9));
  }
  add(files4) {
    if (files4.length === 0) return;
    const room2 = MOST2 - this.images.length;
    this.problem = files4.length > room2 ? TOO_MANY : "";
    for (const file3 of files4.slice(0, room2)) {
      const image5 = { key: crypto.randomUUID(), name: file3.name || "image" };
      this.images = [...this.images, image5];
      const release4 = hold();
      this.preparing = this.preparing.then(async () => {
        await this.prepare(image5, file3);
        release4();
      });
    }
    this.keep();
  }
  remove(key2) {
    this.images = this.images.filter((one) => one.key !== key2);
    this.problem = "";
    dropImage(key2);
    this.keep();
  }
  /** Sends the text and the images. `newest` is the newest message of the conversation, or the newest idea. */
  tell(newest3) {
    const { images: images4 } = this;
    const text15 = this.text.trim();
    const key2 = Math.max(0, ...this.told.map((one) => one.key)) + 1;
    this.told = [...this.told, { key: key2, text: text15, images: images4, at: Date.now(), after: newest3, phase: "waiting" }];
    this.text = this.problem = "";
    this.images = [];
    this.keep();
    const release4 = hold();
    this.queue = this.queue.then(async () => {
      const { idea, ...change2 } = await this.deliver(key2, text15, images4);
      this.change(key2, change2);
      if (idea !== void 0) this.handOver(key2, idea);
      release4();
    });
  }
  /**
   * Finds ideas that have begun although the answer was lost. Without this, the user would send the
   * message once more, and the idea would be there twice.
   */
  find(ideas) {
    for (const [{ key: key2 }, idea] of foundIdeas(ideas, this.told)) this.handOver(key2, idea);
  }
  /** The message has begun this idea, so it goes on in the conversation there. */
  handOver(key2, idea) {
    const one = this.told.find((one2) => one2.key === key2);
    if (!one) return;
    this.told = this.told.filter((other2) => other2 !== one);
    this.begun = idea;
    outboxOf(this.project, idea).take(one);
    this.keep();
  }
  take(one) {
    const key2 = Math.max(0, ...this.told.map(({ key: key3 }) => key3)) + 1;
    this.told = [...this.told, { ...one, key: key2, after: 0, phase: "sent" }];
    this.keep();
  }
  /** Puts a message that was not sent back into the field, above what is there. */
  takeBack(key2) {
    const one = this.told.find((one2) => one2.key === key2);
    if (!one) return;
    this.told = this.told.filter((other2) => other2 !== one);
    this.text = [one.text, this.text].filter((text15) => text15.trim()).join("\n\n");
    const images4 = [...one.images, ...this.images];
    this.images = images4.slice(0, MOST2);
    this.problem = images4.length > MOST2 ? TOO_MANY : "";
    for (const { key: key3 } of images4.slice(MOST2)) dropImage(key3);
    void this.restore();
    this.keep();
  }
  /** Forgets those that have arrived. */
  settle(messages) {
    const { left: left5, arrived } = sortOut(messages, this.told);
    if (arrived.length === 0) return;
    for (const [{ images: images4 }, message3] of arrived) {
      images4.forEach(({ key: key2 }, index) => {
        const blob = blobOf(key2);
        if (blob) give2(this.project, message3.images[index].id, blob);
        dropImage(key2);
      });
    }
    this.told = left5;
    this.keep();
  }
  async prepare(image5, file3) {
    const isWanted = () => this.images.includes(image5);
    try {
      const blob = isWanted() && await shrink(file3);
      if (blob && isWanted()) await keepImage(image5.key, blob);
    } catch (error) {
      if (!isWanted()) return;
      this.images = this.images.filter((one) => one !== image5);
      this.report(error instanceof Unusable ? error.message : `${image5.name} could not be added.`);
    }
    if (!isWanted()) dropImage(image5.key);
    this.keep();
  }
  report(problem9) {
    this.problem = [this.problem, problem9].filter(Boolean).join(" ");
  }
  /** Gets the images back that were stored before the page was loaded again. */
  async restore() {
    const release4 = hold();
    const keys = [...this.images, ...this.told.flatMap(({ images: images4 }) => images4)].map(({ key: key2 }) => key2);
    await this.preparing;
    const missing = await bringBack(keys);
    const gone5 = this.images.filter(({ key: key2 }) => missing.has(key2));
    if (gone5.length > 0) {
      this.images = this.images.filter((one) => !gone5.includes(one));
      this.report(`${gone5.map(({ name: name8 }) => name8).join(", ")} could not be kept. Add it again.`);
    }
    this.keep();
    release4();
  }
  change(key2, change2) {
    this.told = this.told.map((one) => one.key === key2 ? { ...one, ...change2 } : one);
    this.keep();
  }
  /** Uploads the images and then sends the message. Until that, it was certainly not sent. */
  async deliver(key2, text15, images4) {
    const tokens = [];
    const named2 = [];
    for (const image5 of images4) {
      const failed9 = (problem9) => ({ phase: "failed", problem: problem9 });
      const blob = blobOf(image5.key);
      if (!blob) return failed9(`${image5.name} is not there any more.`);
      try {
        const answer3 = await sendImage(this.project, image5.name, blob);
        if (answer3.type !== "uploaded") return failed9(problemIn(answer3)?.[1] ?? texts_default2.connection.unexpected_answer.web);
        tokens.push(answer3.token);
        named2.push({ ...image5, name: answer3.name });
      } catch {
        return failed9(`${image5.name} could not be uploaded.`);
      }
    }
    this.change(key2, { phase: "sending", images: named2 });
    return post(requestOf(this.project, this.to, text15, tokens));
  }
  keep() {
    const { text: text15, images: images4, told } = this;
    if (text15 || images4.length > 0 || told.length > 0) keepDraft(this.place, { text: text15, images: images4, told });
    else removeDraft(this.place);
    this.changed();
  }
};
async function post(request2) {
  try {
    const answer3 = await send(request2);
    if (answer3.type === "done") return { phase: "sent" };
    if (answer3.type === "idea_started") return { phase: "sent", idea: answer3.idea };
    if (answer3.type === "failed") return { phase: "failed", problem: problemIn(answer3)?.[1] };
  } catch {
  }
  return { phase: "unknown" };
}
var all5 = /* @__PURE__ */ new Map();
function outboxOf(project2, to = "planner") {
  const key2 = `${project2} ${to}`;
  const outbox = all5.get(key2) ?? new Outbox(project2, to);
  all5.set(key2, outbox);
  return outbox;
}
var outboxAt = (project2, { isIdeas, idea }) => outboxOf(project2, isIdeas ? idea : void 0);

// src/reading-files.ts
var whyNot = (answer3) => (answer3 && problemIn(answer3)?.[1]) ?? texts_default2.connection.no_answer.web;
function useFileList(project2, sections, canRead) {
  const [read4, setRead] = s2({});
  const [attempt, setAttempt] = s2(0);
  const readAgain = () => setAttempt((last2) => last2 + 1);
  const newest3 = _2({ read: read4, sections });
  newest3.current = { read: read4, sections };
  const asked = _2(void 0);
  y2(() => {
    if (!canRead) return;
    const now2 = { sections: newest3.current.sections, isWaiting: true };
    asked.current = now2;
    const known3 = newest3.current.read.files?.commit ?? null;
    const leave = ask({ type: "list_files", project: project2, known: known3 }, (answer3) => {
      now2.isWaiting = false;
      setRead((last2) => {
        if (answer3?.type !== "files") return { ...last2, problem: whyNot(answer3) };
        const { list: list9 } = answer3;
        if (list9.type === "unchanged") return { files: last2.files };
        if (list9.type === "no_branch") return { hasNoBranch: true };
        const { commit, files: all7, left_out: leftOut, roots } = list9;
        return { files: { commit, all: all7, root: treeOf(all7), leftOut, known: knownFilesOf(all7, leftOut, roots) } };
      });
      if (newest3.current.sections !== now2.sections) readAgain();
    });
    return () => {
      now2.isWaiting = false;
      leave();
    };
  }, [project2, canRead, attempt]);
  y2(() => {
    if (canRead && asked.current && !asked.current.isWaiting && asked.current.sections !== sections) readAgain();
  }, [sections]);
  return [read4, readAgain];
}
function useFile(project2, path3, commit, canRead) {
  const [last2, setLast] = s2({});
  const [attempt, setAttempt] = s2(0);
  const read4 = last2.path === path3 ? last2 : {};
  y2(() => {
    if (!path3 || !commit || !canRead || read4.file?.commit === commit && !read4.problem) return;
    return ask({ type: "read_file", project: project2, path: path3 }, (answer3) => setLast((last3) => answer3?.type === "file" ? { path: path3, file: answer3.file } : { path: path3, file: last3.path === path3 ? last3.file : void 0, problem: whyNot(answer3) }));
  }, [project2, path3, commit, canRead, attempt]);
  return [read4, () => setAttempt((last3) => last3 + 1)];
}

// src/shapes.module.css
var line4 = "shapes_line";
var card3 = "shapes_card";
var above2 = "shapes_above";
var items = "shapes_items";
var head3 = "shapes_head";
var item2 = "shapes_item";
var disc2 = "shapes_disc";
var talk = "shapes_talk";
var bubble = "shapes_bubble";
var graphs = "shapes_graphs";
var chart = "shapes_chart";
var kinds = "shapes_kinds";
var row7 = "shapes_row";
var files3 = "shapes_files";
var entry2 = "shapes_entry";

// src/shapes.tsx
function CardShape() {
  return /* @__PURE__ */ a3("div", { class: card3, children: [
    /* @__PURE__ */ a3("div", { class: line4 }),
    /* @__PURE__ */ a3("div", { class: line4 })
  ] });
}
function TasksShape() {
  return /* @__PURE__ */ a3("div", { "aria-hidden": "true", children: [
    /* @__PURE__ */ a3("div", { class: above2 }),
    /* @__PURE__ */ a3("div", { class: items, children: [
      /* @__PURE__ */ a3("div", { class: head3 }),
      [1, 2, 3, 4].map((key2) => /* @__PURE__ */ a3(ItemShape, {}, key2))
    ] })
  ] });
}
function ItemShape() {
  return /* @__PURE__ */ a3("div", { class: item2, children: [
    /* @__PURE__ */ a3("div", { class: disc2 }),
    /* @__PURE__ */ a3("div", { children: [
      /* @__PURE__ */ a3("div", { class: line4 }),
      /* @__PURE__ */ a3("div", { class: line4 })
    ] })
  ] });
}
function TalkShape() {
  return /* @__PURE__ */ a3("div", { class: talk, "aria-hidden": "true", children: [1, 2, 3].map((key2) => /* @__PURE__ */ a3("div", { class: bubble, children: [
    /* @__PURE__ */ a3("div", { class: line4 }),
    /* @__PURE__ */ a3("div", { class: line4 })
  ] }, key2)) });
}
function GraphsShape() {
  return /* @__PURE__ */ a3("div", { class: graphs, "aria-hidden": "true", children: [
    /* @__PURE__ */ a3("div", { class: line4 }),
    /* @__PURE__ */ a3("div", { class: line4 }),
    /* @__PURE__ */ a3("div", { class: chart, children: [45, 80, 30, 65, 50, 90, 60].map((height, key2) => /* @__PURE__ */ a3("div", { style: { height: `${height}%` } }, key2)) }),
    /* @__PURE__ */ a3("div", { class: kinds }),
    [1, 2, 3, 4, 5].map((key2) => /* @__PURE__ */ a3("div", { class: row7, children: /* @__PURE__ */ a3("div", { class: line4 }) }, key2))
  ] });
}
function FilesShape() {
  return /* @__PURE__ */ a3("div", { class: files3, "aria-hidden": "true", children: [1, 2, 3, 4, 5, 6].map((key2) => /* @__PURE__ */ a3("div", { class: entry2, children: /* @__PURE__ */ a3("div", { class: line4 }) }, key2)) });
}

// src/files.tsx
function FilesPage(props) {
  const { id, project: project2, place: place9, isActive, view, limits: limits2, areLimitsOld, status: status2, isOld, list: list9, onListAgain, onCanCover } = props;
  const { folder: folder3, file: path3, line: line9, lastLine, isFromReview } = place9;
  const isCurrent = status2[0] === "good";
  const isStopped = project2?.state === "stopped";
  const canRead = isActive && isCurrent && !isStopped;
  const { files: files4, hasNoBranch } = list9;
  const [read4, readAgain] = useFile(id, path3, files4?.commit, canRead);
  const page11 = _2(null);
  const title12 = _2(null);
  const tree2 = _2(null);
  const content6 = _2(null);
  const results2 = _2(null);
  const field3 = _2(null);
  const hasFile = path3 !== void 0 && !isStopped;
  const [chosen3, setChosen] = s2(knownFilesView);
  const isLarge = useMedia(LARGE);
  const isWide = useMedia(WIDE);
  const filesView = chosen3 ?? (isLarge ? "columns" : "tree");
  const hasChanged = _2(false);
  const choose = (next3) => {
    hasChanged.current = true;
    keepFilesView(next3);
    setChosen(next3);
  };
  const root = files4?.root;
  const columns3 = A2(
    () => root && filesView === "columns" && !isStopped ? columnsOf(root, folder3, path3) : void 0,
    [root, filesView, isStopped, folder3, path3]
  );
  const isBeside = !!columns3 && isWide;
  const [text15, setText] = useKeptState(`search ${id}`, () => "", true);
  const canSearch = !isStopped && !hasNoBranch;
  const isSearching = canSearch && wordsIn(text15).length > 0;
  const inColumns = !!columns3 || isSearching && filesView === "columns";
  useKeyboard(page11);
  const opened2 = `${path3}:${line9 ?? ""}-${lastLine ?? ""} ${openings}`;
  const isAbove = hasFile && !isBeside;
  const canCover = !isStopped && !isBeside;
  d2(() => onCanCover(canCover), [canCover]);
  useCovered({ page: page11, title: title12 }, isAbove);
  useKeptScroll(tree2, `files ${id}`, void 0, true);
  useKeptScroll(results2, `found ${id}`, void 0, true);
  const here2 = { project: id, isFiles: true, view };
  const itsFolder = { ...here2, folder: parentOf(path3 ?? "") };
  const from = cameFrom();
  const askAbout = (line10) => {
    outboxOf(id).mention(line10 === void 0 ? path3 : `${path3}:${line10}`);
    goAside({ project: id, isPlanner: true, view });
  };
  const old4 = isOld ? old : "";
  const listProblem = list9.problem && isCurrent && /* @__PURE__ */ a3(Problem2, { text: `The files could not be loaded. ${list9.problem}`, onAgain: onListAgain });
  const leftOut = !!files4 && files4.leftOut > 0 && /* @__PURE__ */ a3("p", { class: hint, children: [
    files4.leftOut.toLocaleString("en"),
    " more ",
    files4.leftOut === 1 ? "file is" : "files are",
    " not shown."
  ] });
  const fileName = path3 === void 0 ? "" : read4.file?.name ?? path3.replace(/\p{C}/gu, "�");
  const [name8, above5] = [nameIn(fileName), parentOf(fileName)];
  const back2 = { label: from ? `Back to the ${from}` : texts_default.files.back_button.web, onBack: () => goUpTo(itsFolder) };
  const onAsk = hasNoBranch || read4.file?.content.type === "missing" ? void 0 : () => askAbout();
  const note6 = isFromReview && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.files.only_merged.web });
  const filePart = hasFile && /* @__PURE__ */ a3(FilePart, { name: `file ${id} ${path3}`, line: line9, ...{ content: content6, isActive, isBeside }, old: isBeside ? "" : old4, children: [
    !isBeside && listProblem,
    !list9.problem && read4.problem && isCurrent && /* @__PURE__ */ a3(Problem2, { text: `This file could not be loaded. ${read4.problem}`, onAgain: readAgain }),
    hasNoBranch ? /* @__PURE__ */ a3("p", { class: hint, children: texts_default.files.no_branch.web }) : read4.file ? /* @__PURE__ */ a3(
      FileContent,
      {
        ...{ path: path3, line: line9, lastLine, isFromReview, view },
        project: id,
        file: read4.file,
        onBack: () => (from ? goBeside : goUpTo)(itsFolder),
        onAsk: askAbout
      }
    ) : !read4.problem && !list9.problem && /* @__PURE__ */ a3(FilesShape, {})
  ] }, opened2);
  const result3 = () => results2.current?.querySelector('[tabindex="0"]');
  const resultsPart = isSearching && /* @__PURE__ */ a3("div", { ref: results2, class: `${list3} ${results} ${inColumns ? "" : old4}`, inert: isAbove, children: [
    listProblem,
    files4 && /* @__PURE__ */ a3(
      FoundFiles,
      {
        ...{ text: text15, field: field3, isActive },
        files: files4.all,
        leftOut: files4.leftOut,
        scroller: results2,
        file: path3,
        onFile: (file3) => (inColumns ? goBeside : goTo)({ ...here2, file: file3 }),
        onClear: () => setText("")
      }
    ),
    !files4 && !list9.problem && /* @__PURE__ */ a3(FilesShape, {})
  ] });
  return /* @__PURE__ */ a3("main", { ref: page11, class: `${page4} ${isBeside ? wide3 : ""}`, children: [
    isAbove ? /* @__PURE__ */ a3(
      Bar,
      {
        bar: title12,
        title: name8,
        canSelect: true,
        state: above5 ? /* @__PURE__ */ a3(ShortName, { name: above5 }) : project2 ? nameOf2(project2) : status2[1],
        status: status2,
        back: back2,
        own: onAsk ? { label: texts_default.files.ask_planner_button.web, Icon: CommentIcon, onPress: onAsk } : void 0,
        runs: project2?.state === "paused" ? project2 : void 0,
        limits: /* @__PURE__ */ a3(LimitsButton, { windows: limits2, place: { ...here2, ...place9 }, isOld: areLimitsOld }),
        children: note6
      }
    ) : /* @__PURE__ */ a3(BarRow, { bar: title12, children: !isStopped && /* @__PURE__ */ a3("div", { class: `${tools} ${canSearch ? withField : ""}`, children: [
      /* @__PURE__ */ a3(FilesSwitch, { view: filesView, onChoose: choose }),
      canSearch && /* @__PURE__ */ a3(
        SearchField,
        {
          ...{ field: field3, text: text15 },
          onChange: setText,
          onDown: () => result3()?.focus(),
          onEnter: () => result3()?.click()
        }
      )
    ] }) }),
    /* @__PURE__ */ a3("div", { class: middle, children: [
      inColumns ? /* @__PURE__ */ a3("div", { class: `${isBeside ? beside : ""} ${old4}`, children: [
        columns3 && /* @__PURE__ */ a3(
          Columns,
          {
            columns: columns3,
            isActive: isActive && !isSearching,
            project: id,
            file: path3,
            isWide: isBeside,
            isCovered: isAbove || isSearching,
            onFolder: (folder4) => goBeside({ ...here2, folder: folder4 }),
            onFile: (file3) => goBeside({ ...here2, file: file3 }),
            before: listProblem,
            after: leftOut
          }
        ),
        resultsPart,
        isBeside && hasFile && /* @__PURE__ */ a3("div", { class: pane, children: [
          /* @__PURE__ */ a3(FileTitle, { ...{ name: name8, above: above5, onAsk, ...back2 }, children: note6 }),
          filePart
        ] })
      ] }) : /* @__PURE__ */ a3("div", { ref: tree2, class: `${list3} ${old4}`, inert: hasFile || isSearching, children: [
        isStopped && /* @__PURE__ */ a3("p", { class: hint, children: texts_default.files.stopped.web }),
        !isStopped && listProblem,
        !isStopped && hasNoBranch && /* @__PURE__ */ a3("p", { class: hint, children: texts_default.files.no_branch.web }),
        !isStopped && files4 && /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3(
            FileTree,
            {
              folder: folder3,
              isActive: isActive && !isSearching,
              project: id,
              root: files4.root,
              scroller: tree2,
              file: path3,
              isInstead: hasChanged.current,
              onFolder: (folder4) => goOver({ ...here2, folder: folder4 }),
              onFile: (file3) => goTo({ ...here2, file: file3 })
            }
          ),
          leftOut
        ] }),
        !isStopped && !files4 && !hasNoBranch && !list9.problem && /* @__PURE__ */ a3(FilesShape, {})
      ] }),
      !inColumns && resultsPart,
      !isBeside && filePart
    ] })
  ] });
}
var VIEWS2 = [
  ["tree", texts_default.files.tree_button.web, TreeIcon],
  ["columns", texts_default.files.columns_button.web, ColumnsIcon]
];
function FilesSwitch({ view, onChoose }) {
  return /* @__PURE__ */ a3("div", { class: switch2, role: "group", "aria-label": texts_default.views.label.web, children: VIEWS2.map(([one, name8, ViewIcon]) => /* @__PURE__ */ a3("button", { class: link5, type: "button", "aria-pressed": one === view, "aria-label": name8, title: name8, onClick: () => onChoose(one), children: [
    /* @__PURE__ */ a3(ViewIcon, {}),
    /* @__PURE__ */ a3("span", { class: word2, children: name8 })
  ] }, one)) });
}
function FileTitle({ name: name8, above: above5, label: label3, onBack, onAsk, children }) {
  return /* @__PURE__ */ a3("div", { class: file2, children: [
    /* @__PURE__ */ a3("button", { class: back, type: "button", "aria-label": label3, onClick: onBack, children: /* @__PURE__ */ a3(BackIcon, {}) }),
    /* @__PURE__ */ a3("div", { class: `can-select ${names2}`, children: [
      /* @__PURE__ */ a3("h2", { children: name8 }),
      above5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: /* @__PURE__ */ a3(ShortName, { name: above5 }) }),
      children
    ] }),
    onAsk && /* @__PURE__ */ a3("button", { class: `${small} ${ask3}`, type: "button", onClick: onAsk, children: texts_default.files.ask_planner_button.web })
  ] });
}
function Problem2({ text: text15, onAgain }) {
  return /* @__PURE__ */ a3("div", { class: problem4, children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: text15 }),
    /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: onAgain, children: texts_default.buttons.try_again })
  ] });
}
function FilePart({ name: name8, line: line9, content: content6, isActive, isBeside, old: old4, children }) {
  const [comes] = s2(() => isActive && mayMove());
  useKeptScroll(content6, line9 === void 0 ? name8 : `${name8}:${line9}`, void 0, line9 === void 0);
  d2(() => {
    if (isActive && !isBeside && !document.activeElement?.closest("nav, dialog")) content6.current.focus({ preventScroll: true });
  }, []);
  return /* @__PURE__ */ a3("div", { ref: content6, "data-files": true, class: `${list3} ${content3} ${comes ? coming2 : ""} ${old4}`, tabIndex: isBeside ? 0 : -1, children });
}

// src/fresh.tsx
function FreshSheet(props) {
  const { frame: frame2, project: project2, conversation } = props;
  useStore(conversation);
  const { messages, session } = conversation;
  const isCurrent = props.isCurrent && !!messages;
  const question2 = session?.type === "goes_on" ? session.question : void 0;
  const last2 = _2(void 0);
  if (question2) last2.current = question2;
  const canStart = !!question2 && project2.state !== "paused";
  const { isSending, isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4 } = useDecision({ ...props, isCurrent }, canStart, {
    stopped: texts_default.start_fresh.stopped.web,
    over: whyNot2(project2, session),
    noAnswer: texts_default.start_fresh.no_answer.web
  });
  const start2 = () => send4(void 0, "", { type: "start_fresh", project: project2.id }, () => {
  });
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    /* @__PURE__ */ a3("p", { class: COLORS.quiet, role: "status", children: isCurrent ? notice5 : texts_default.deciding.not_connected.web }, "why"),
    !isOver2 && /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("button", { class: key, type: "button", disabled: isSending, onClick: frame2.onLeave, children: texts_default.questions.no_go_on }, "no"),
      /* @__PURE__ */ a3("button", { class: go, type: "button", disabled: !canSend, onClick: start2, children: isSending ? texts_default.buttons.sending.web : texts_default.questions.yes_start_fresh }, "yes")
    ] })
  ] });
  return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: "fresh", name: texts_default.start_fresh.title.web, actions: actions2, children: /* @__PURE__ */ a3("p", { children: last2.current }) });
}
function whyNot2({ state: state9 }, session) {
  if (state9 === "paused") return texts_default.start_fresh.paused.web;
  if (session?.type === "waits") return `${session.words}.`;
  if (session?.type === "starts_fresh") return texts_default.start_fresh.starts.web;
  return texts_default.start_fresh.impossible.web;
}

// src/view.ts
var CELL = { x: 7.25, y: 23 };
var NORMAL = 1;
var LARGEST2 = 2;
var MARGIN = 16;
var SLACK = { room: 0.4, graph: 0.5 };
var clamp = (value, least, most2) => Math.min(most2, Math.max(least, value));
function smallest(graph, room2) {
  const wide4 = (room2.right - room2.left - 2 * MARGIN) / (graph.width * CELL.x);
  const high = (room2.bottom - room2.top - 2 * MARGIN) / (graph.height * CELL.y);
  return clamp(Math.min(wide4, high), 0.01, NORMAL);
}
function largest(box8, room2) {
  return clamp((room2.right - room2.left - 2 * MARGIN) / (box8.width * CELL.x), NORMAL, LARGEST2);
}
function whole2(graph, room2, corner) {
  const scale = smallest(graph, room2);
  const view = {
    scale,
    x: (room2.left + room2.right - graph.width * CELL.x * scale) / 2,
    y: (room2.top + room2.bottom - graph.height * CELL.y * scale) / 2
  };
  const end3 = placeOf3(view, { x: graph.width, y: graph.height });
  if (!corner || end3.x < corner.x || end3.y < corner.y) return view;
  return whole2(graph, { ...room2, right: corner.x });
}
function limitAxis(at5, length, start2, end3, isStrict) {
  if (isStrict) {
    const isSmall = length + 2 * MARGIN <= end3 - start2;
    return isSmall ? (start2 + end3 - length) / 2 : clamp(at5, end3 - MARGIN - length, start2 + MARGIN);
  }
  const slack = Math.min((end3 - start2) * SLACK.room, length * SLACK.graph);
  return clamp(at5, Math.min(start2, end3 - length) - slack, Math.max(start2, end3 - length) + slack);
}
function limit2(view, graph, room2, isStrict = false) {
  const { scale } = view;
  return {
    scale,
    x: limitAxis(view.x, graph.width * CELL.x * scale, room2.left, room2.right, isStrict),
    y: limitAxis(view.y, graph.height * CELL.y * scale, room2.top, room2.bottom, isStrict)
  };
}
function zoom(view, point, factor, least, most2) {
  const scale = clamp(view.scale * factor, least, most2);
  const change2 = scale / view.scale;
  return {
    scale,
    x: point.x - (point.x - view.x) * change2,
    y: point.y - (point.y - view.y) * change2
  };
}
function placeOf3(view, cell) {
  return { x: view.x + cell.x * CELL.x * view.scale, y: view.y + cell.y * CELL.y * view.scale };
}
function startAt(cell, box8, graph, room2) {
  if (smallest(graph, room2) >= NORMAL) return whole2(graph, room2);
  const view = {
    scale: NORMAL,
    x: room2.left + (room2.right - room2.left - box8.width * CELL.x) / 4 - cell.x * CELL.x,
    y: room2.top + (room2.bottom - room2.top - box8.height * CELL.y) / 3 - cell.y * CELL.y
  };
  return limit2(view, graph, room2, true);
}
function reveal(view, cell, box8, room2) {
  const at5 = placeOf3(view, cell);
  const move = (at6, length, start2, end3) => Math.max(start2 + MARGIN - at6, Math.min(0, end3 - MARGIN - length - at6));
  return {
    scale: view.scale,
    x: view.x + move(at5.x, box8.width * CELL.x * view.scale, room2.left, room2.right),
    y: view.y + move(at5.y, box8.height * CELL.y * view.scale, room2.top, room2.bottom)
  };
}
function between(from, to, part6) {
  const scale = from.scale * (to.scale / from.scale) ** part6;
  const isZoom = Math.abs(to.scale / from.scale - 1) > 1e-3;
  const way = isZoom ? (scale - from.scale) / (to.scale - from.scale) : part6;
  return { scale, x: from.x + (to.x - from.x) * way, y: from.y + (to.y - from.y) * way };
}

// src/camera.ts
var DURATION = 170;
var FRICTION = 4e-3;
var SLOWEST2 = 0.02;
var isCalm2 = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
var Camera = class {
  at = { scale: 1, x: 0, y: 0 };
  frame = 0;
  /** What moves on its own. Returns whether it goes on. */
  step;
  draw;
  /** `draw` is called at most once for each frame. */
  constructor(draw3) {
    this.draw = draw3;
  }
  now() {
    return this.at;
  }
  /** Is there at once, and ends every other movement. */
  put(view) {
    this.step = void 0;
    this.at = view;
    this.request();
  }
  /** Goes there on its own. */
  glide(to) {
    if (isCalm2()) return this.put(to);
    const from = this.at;
    let start2;
    this.step = (time4) => {
      start2 ??= time4;
      const part6 = Math.min(1, (time4 - start2) / DURATION);
      this.at = part6 === 1 ? to : between(from, to, 1 - (1 - part6) ** 3);
      return part6 < 1;
    };
    this.request();
  }
  /** Goes on with the speed of the finger. `limit` keeps it where it can be. */
  push(speed, limit3) {
    if (isCalm2()) return;
    let { x: x3, y: y3 } = speed;
    let last2;
    this.step = (time4) => {
      const passed = time4 - (last2 ?? time4);
      last2 = time4;
      const next3 = { ...this.at, x: this.at.x + x3 * passed, y: this.at.y + y3 * passed };
      this.at = limit3(next3);
      if (this.at.x !== next3.x) x3 = 0;
      if (this.at.y !== next3.y) y3 = 0;
      const rest5 = Math.exp(-FRICTION * passed);
      [x3, y3] = [x3 * rest5, y3 * rest5];
      return Math.hypot(x3, y3) > SLOWEST2;
    };
    this.request();
  }
  /** Draws it again where it is, such as in another size of the window. */
  request() {
    this.frame ||= requestAnimationFrame((time4) => {
      this.frame = 0;
      if (this.step && !this.step(time4)) this.step = void 0;
      this.draw();
      if (this.step) this.request();
    });
  }
  end() {
    cancelAnimationFrame(this.frame);
    this.frame = 0;
    this.step = void 0;
  }
};

// src/graph.module.css
var surface = "graph_surface";
var ways = "graph_ways";
var world = "graph_world";
var box6 = "graph_box";
var good3 = "graph_good";
var bad6 = "graph_bad";
var working5 = "graph_working";
var you4 = "graph_you";
var rest3 = "graph_rest";
var hold3 = "graph_hold";
var strip = "graph_strip";
var text8 = "graph_text";
var title7 = "graph_title";
var state4 = "graph_state";
var named = "graph_named";
var milestone2 = "graph_milestone";
var icon = "graph_icon";
var number3 = "graph_number";
var only2 = "graph_only";
var selecting = "graph_selecting";
var needs = "graph_needs";
var waits = "graph_waits";
var first2 = "graph_first";
var second2 = "graph_second";
var selected = "graph_selected";
var behind = "graph_behind";
var top3 = "graph_top";
var zoom2 = "graph_zoom";
var bottom = "graph_bottom";
var control = "graph_control";
var problem5 = "graph_problem";
var card4 = "graph_card";
var controls = "graph_controls";
var finished2 = "graph_finished";
var empty2 = "graph_empty";
var low = "graph_low";
var about5 = "graph_about";
var does = "graph_does";
var legend = "graph_legend";
var more3 = "graph_more";

// src/graph-rows.module.css
var scroller2 = "graph_rows_scroller";
var list4 = "graph_rows_list";
var row8 = "graph_rows_row";
var text9 = "graph_rows_text";
var title8 = "graph_rows_title";
var state5 = "graph_rows_state";
var milestone3 = "graph_rows_milestone";
var rest4 = "graph_rows_rest";
var hold4 = "graph_rows_hold";
var about6 = "graph_rows_about";
var lines3 = "graph_rows_lines";
var all6 = "graph_rows_all";
var needs2 = "graph_rows_needs";
var waits2 = "graph_rows_waits";
var strong = "graph_rows_strong";
var further = "graph_rows_further";
var chosen = "graph_rows_chosen";
var dot2 = "graph_rows_dot";
var ring = "graph_rows_ring";
var selecting2 = "graph_rows_selecting";
var first3 = "graph_rows_first";
var second3 = "graph_rows_second";
var selected2 = "graph_rows_selected";

// src/rows.ts
function linksOf(ways2) {
  const all7 = new Map(ways2.flatMap(({ from, to }) => to.map((one) => [`${from} ${one}`, { from, to: one }])));
  return [...all7.values()];
}
function planOf(all7, links) {
  const tasks2 = [...all7].sort((a4, b) => a4 - b);
  const places2 = new Map(tasks2.map((task3, place9) => [task3, place9]));
  const needs4 = tasks2.map(() => []);
  const users = tasks2.map(() => []);
  for (const link7 of links) {
    const [from, to] = [places2.get(link7.from), places2.get(link7.to)];
    if (from === void 0 || to === void 0) continue;
    needs4[to].push(from);
    users[from].push(to);
  }
  return { tasks: tasks2, needs: needs4, users };
}
function sorted2({ tasks: tasks2, needs: needs4, users }) {
  const order = [];
  const row13 = [];
  const missing = needs4.map((all7) => all7.length);
  const waiting3 = users.map((all7) => all7.length);
  const ready = new Set([...tasks2.keys()].filter((task3) => missing[task3] === 0));
  const rank = (task3) => [
    needs4[task3].filter((need) => waiting3[need] === 1).length - (waiting3[task3] > 0 ? 1 : 0),
    Math.max(-1, ...needs4[task3].map((need) => row13[need])),
    -task3
  ];
  const isBetter = (one, other2) => {
    const first5 = one.findIndex((value, index) => value !== other2[index]);
    return first5 >= 0 && one[first5] > other2[first5];
  };
  while (ready.size > 0) {
    let next3;
    for (const task4 of ready) {
      const one = { task: task4, rank: rank(task4) };
      if (!next3 || isBetter(one.rank, next3.rank)) next3 = one;
    }
    const { task: task3 } = next3;
    ready.delete(task3);
    row13[task3] = order.length;
    order.push(task3);
    for (const need of needs4[task3]) waiting3[need] -= 1;
    for (const user of users[task3]) {
      missing[user] -= 1;
      if (missing[user] === 0) ready.add(user);
    }
  }
  return order;
}
function place7({ tasks: tasks2, users }, order, most2) {
  const row13 = [];
  order.forEach((task3, index) => row13[task3] = index);
  const lines5 = [];
  const hidden3 = [];
  let lanes = 0;
  let open9 = [];
  const rows5 = order.map((task3, index) => {
    const ending = () => open9.filter(({ ends }) => ends.at(-1) === index);
    while (open9.length + (ending().length > 0 ? 0 : 1) > most2 && open9.length > 0) {
      const wayOf = ({ start: start2, ends }) => ends.find((end3) => end3 >= index) - Math.max(start2, ...ends.filter((end3) => end3 < index));
      const cut = open9.reduce((far2, one) => wayOf(one) > wayOf(far2) ? one : far2);
      for (const end3 of cut.ends) if (end3 >= index) hidden3.push({ from: cut.from, to: tasks2[order[end3]] });
      cut.ends = cut.ends.filter((end3) => end3 < index);
      open9 = open9.filter((line9) => line9 !== cut);
    }
    const near2 = open9.find(({ ends }) => ends.includes(index))?.lane ?? 0;
    const used = new Set(open9.map(({ lane: lane2 }) => lane2));
    const free = [...Array(lanes).keys()].filter((lane2) => !used.has(lane2));
    const lane = ending()[0]?.lane ?? free.sort((a4, b) => Math.abs(a4 - near2) - Math.abs(b - near2))[0] ?? lanes;
    lanes = Math.max(lanes, lane + 1);
    open9 = open9.filter(({ ends }) => ends.at(-1) > index);
    if (users[task3].length > 0) {
      const ends = users[task3].map((user) => row13[user]).sort((a4, b) => a4 - b);
      const line9 = { from: tasks2[task3], lane, start: index, ends };
      lines5.push(line9);
      open9.push(line9);
    }
    return { task: tasks2[task3], lane, passes: [] };
  });
  for (const { lane, start: start2, ends } of lines5) {
    for (let index = start2 + 1; index < (ends.at(-1) ?? 0); index += 1) rows5[index].passes.push(lane);
  }
  return { rows: rows5, lines: lines5.filter(({ ends }) => ends.length > 0), lanes, hidden: hidden3 };
}
function rowsOf3(tasks2, links, most2) {
  const plan = planOf(tasks2, links);
  const order = sorted2(plan);
  const all7 = place7(plan, order, most2);
  if (all7.hidden.length === 0) return all7;
  const { rows: rows5, lines: lines5, lanes, hidden: hidden3 } = place7(plan, order, most2 - 1);
  return {
    rows: rows5.map((row13) => ({ ...row13, lane: row13.lane + 1, passes: row13.passes.map((lane) => lane + 1) })),
    lines: lines5.map((line9) => ({ ...line9, lane: line9.lane + 1 })),
    lanes: lanes + 1,
    hidden: hidden3
  };
}
function traced({ rows: rows5, lines: lines5, lanes, hidden: hidden3 }, links) {
  const places2 = new Map(rows5.map(({ task: task3 }, index) => [task3, index]));
  const begun = new Map(lines5.map((line9) => [line9.from, line9]));
  const isHidden = new Set(hidden3.map(({ from, to }) => `${from} ${to}`));
  const traces = [];
  const added3 = [];
  const missing = [];
  for (const { from, to, relation } of links) {
    const [start2, end3] = [places2.get(from), places2.get(to)];
    if (start2 === void 0 || end3 === void 0) continue;
    if (!isHidden.has(`${from} ${to}`)) traces.push({ relation, lane: begun.get(from).lane, start: start2, end: end3 });
    else if (relation.level === 1) added3.push({ relation, lane: 0, start: start2, end: end3 });
    else missing.push({ relation, start: start2, end: end3 });
  }
  for (const one of missing.sort((a4, b) => a4.end - a4.start - (b.end - b.start))) {
    const { start: start2, end: end3 } = one;
    const isFree4 = (lane2) => rows5.slice(start2, end3 + 1).every((row13, index) => {
      const isInside = index > 0 && index < end3 - start2;
      return !row13.passes.includes(lane2) && !(isInside && row13.lane === lane2);
    }) && // Two lines in one lane look connected, which is only right if they begin or end at the same task.
    added3.every((other2) => other2.lane !== lane2 || other2.start >= end3 || other2.end <= start2 || other2.start === start2 || other2.end === end3);
    const lane = [...Array(lanes).keys()].find(isFree4);
    if (lane !== void 0) added3.push({ ...one, lane });
  }
  return [...traces, ...added3];
}

// src/related.ts
var RELATIONS = [
  { direction: "needs", level: 2 },
  { direction: "waits", level: 2 },
  { direction: "needs", level: 1 },
  { direction: "waits", level: 1 }
];
var WORDS2 = {
  needs: ["needed by the selected task", "needed one level further"],
  waits: ["waits for the selected task", "waits one level further"]
};
var nameOf5 = ({ direction, level }) => WORDS2[direction][level - 1];
function relatedTo(selected3, ways2) {
  const tasks2 = /* @__PURE__ */ new Map();
  if (selected3 === void 0) return { tasks: tasks2, links: [], layers: [{ ways: ways2 }] };
  const all7 = linksOf(ways2);
  const needed = new Set(all7.filter(({ to }) => to === selected3).map(({ from }) => from));
  const waiting3 = new Set(all7.filter(({ from }) => from === selected3).map(({ to }) => to));
  const between2 = (from, to) => {
    if (to === selected3) return { direction: "needs", level: 1 };
    if (from === selected3) return { direction: "waits", level: 1 };
    if (needed.has(to)) return { direction: "needs", level: 2 };
    return waiting3.has(from) ? { direction: "waits", level: 2 } : void 0;
  };
  const links = all7.flatMap(({ from, to }) => {
    const relation = between2(from, to);
    return relation ? [{ from, to, relation }] : [];
  });
  for (const level of [1, 2]) {
    for (const { from, to, relation } of links) {
      const other2 = relation.direction === "needs" ? from : to;
      if (relation.level === level && !tasks2.has(other2)) tasks2.set(other2, relation);
    }
  }
  const rest5 = [];
  const layers = RELATIONS.map((relation) => ({ relation, ways: [] }));
  for (const way of ways2) {
    const relations = way.to.flatMap((to) => between2(way.from, to) ?? []);
    const closest = relations.find(({ level }) => level === 1) ?? relations[0];
    const layer2 = layers.find(({ relation: { direction, level } }) => direction === closest?.direction && level === closest.level);
    (layer2?.ways ?? rest5).push(way);
  }
  return { tasks: tasks2, links, layers: [{ ways: rest5 }, ...layers] };
}
function countOf({ tasks: tasks2 }, direction) {
  const levels = [...tasks2.values()].filter((one) => one.direction === direction).map(({ level }) => level);
  const first5 = levels.filter((level) => level === 1).length;
  return [first5, levels.length - first5];
}

// src/graph-rows.tsx
var HEIGHT = { rem: 3.25, least: 44 };
var EDGE2 = 6;
var GAP = { least: 9, most: 16 };
var PART2 = 1 / 3;
var WAY = 90;
var ARROWS = { ArrowUp: -WAY, ArrowDown: WAY };
var heightOf = () => Math.max(HEIGHT.least, Math.round(HEIGHT.rem * parseFloat(getComputedStyle(document.documentElement).fontSize)));
function GraphRows(props) {
  const { isActive, project: project2, isOld, graph, shown, first: first5, chosen: chosen3, selected: selected3, related, onSelect, isInstead } = props;
  const { handle, around: { behind: behind3, top: top5, low: low2 } } = props;
  const scroller3 = _2(null);
  const list9 = _2(null);
  const [size2, setSize] = s2(() => ({ width: innerWidth, row: heightOf(), height: 0 }));
  const most2 = Math.max(3, Math.floor((size2.width * PART2 - EDGE2) / GAP.least));
  const all7 = A2(
    () => graph && rowsOf3(graph.boxes.map(({ task: task3 }) => task3), linksOf(graph.ways), most2),
    [graph, most2]
  );
  const gap2 = Math.max(GAP.least, Math.min(GAP.most, (size2.width * PART2 - EDGE2) / (all7?.lanes ?? 1)));
  const lines5 = EDGE2 + gap2 * (all7?.lanes ?? 0);
  const [seen2] = useKeptState(`rows ${project2}`, () => ({}), true);
  const place9 = all7?.rows.findIndex(({ task: task3 }) => task3 === selected3) ?? -1;
  const wasChosen = _2(isInstead ? void 0 : chosen3);
  const wasThere = _2(false);
  const measure = () => {
    const { style } = scroller3.current;
    style.setProperty("--above", `${top5.current.offsetTop + top5.current.offsetHeight}px`);
    style.setProperty("--below", `${low2.current.offsetHeight}px`);
    style.setProperty("--row", `${size2.row}px`);
    style.setProperty("--lines", `${lines5}px`);
  };
  const free = () => {
    const { scrollPaddingTop, scrollPaddingBottom } = getComputedStyle(scroller3.current);
    return (scroller3.current.clientHeight - parseFloat(scrollPaddingTop) - parseFloat(scrollPaddingBottom)) / size2.row;
  };
  const scrollTo = (place10, isSmooth = false) => {
    scroller3.current.scrollTo({ top: place10 * size2.row, behavior: isSmooth && !isCalm() ? "smooth" : "instant" });
  };
  const reveal2 = (place10, isSmooth) => {
    const now2 = scroller3.current.scrollTop / size2.row;
    const lowest = place10 + 1.5 - free();
    if (place10 < now2) scrollTo(place10 - 0.5, isSmooth);
    else if (lowest > now2) scrollTo(lowest, isSmooth);
  };
  const isInView = _2(false);
  const remember = () => {
    const now2 = scroller3.current.scrollTop / size2.row;
    isInView.current = place9 >= 0 && place9 + 1 > now2 && place9 < now2 + free();
    if (all7) Object.assign(seen2, { top: now2, tasks: all7.rows.map(({ task: task3 }) => task3) });
  };
  const newest3 = _2(measure);
  newest3.current = measure;
  d2(() => {
    if (isActive) measure();
  });
  d2(() => {
    if (!isActive) return;
    const update = () => {
      newest3.current();
      const next3 = { width: list9.current.clientWidth, row: heightOf(), height: scroller3.current.clientHeight };
      const isSame3 = (last2) => last2.width === next3.width && last2.row === next3.row && last2.height === next3.height;
      setSize((last2) => isSame3(last2) ? last2 : next3);
    };
    const observer = new ResizeObserver(update);
    for (const element of [scroller3, behind3, top5, low2]) observer.observe(element.current);
    return () => observer.disconnect();
  }, [isActive]);
  d2(() => {
    if (!all7) return;
    const tasks2 = all7.rows.map(({ task: task3 }) => task3);
    if (seen2.tasks) scrollTo(follow2(seen2, tasks2, selected3, free()));
    else {
      const start2 = tasks2.indexOf(selected3 ?? first5?.task ?? -1);
      if (start2 >= 0) scrollTo(start2 - (free() - 1) / 3);
    }
    const wasInView = isInView.current;
    remember();
    isInView.current = wasInView;
  }, [all7, size2.row]);
  d2(() => {
    const isSmooth = wasThere.current;
    wasThere.current = !!all7;
    if (place9 < 0) return;
    const isSame3 = selected3 === wasChosen.current;
    wasChosen.current = void 0;
    if (isSame3) return;
    reveal2(place9, isSmooth);
    isInView.current = true;
  }, [selected3, !all7]);
  d2(() => {
    if (place9 >= 0 && isInView.current) reveal2(place9, false);
  }, [size2.height]);
  handle.current = {
    onKey: ({ key: key2, repeat: repeat2 }) => {
      const way = ARROWS[key2];
      if (way === void 0) return false;
      scroller3.current.scrollBy({ top: way, behavior: repeat2 || isCalm() ? "instant" : "smooth" });
      return true;
    }
  };
  const drawn = A2(() => all7 && /* @__PURE__ */ a3(Lines2, { all: all7, gap: gap2, row: size2.row }), [all7, gap2, size2.row]);
  const traces = A2(() => all7 && traced(all7, related.links), [all7, related]);
  return /* @__PURE__ */ a3(
    "div",
    {
      ref: scroller3,
      class: `${scroller2} ${isOld ? old : ""}`,
      onScroll: remember,
      onClick: ({ target }) => {
        const row13 = target instanceof Element ? target.closest("[data-task]") : null;
        const task3 = row13 ? Number(row13.dataset.task) : void 0;
        onSelect(task3 === selected3 ? void 0 : task3);
      },
      children: /* @__PURE__ */ a3("div", { ref: list9, class: `${list4} ${selected3 === void 0 ? "" : selecting2}`, children: [
        all7?.rows.map(({ task: task3 }) => {
          const one = shown.get(keyOf4(task3, null));
          return one ? /* @__PURE__ */ a3(TaskRow, { ...one, task: task3, isSelected: task3 === selected3, relation: related.tasks.get(task3) }, task3) : /* @__PURE__ */ a3("div", { class: row8 }, task3);
        }),
        all7 && all7.rows.length > 0 && /* @__PURE__ */ a3("svg", { class: lines3, width: lines5, height: all7.rows.length * size2.row, "aria-hidden": "true", children: [
          drawn,
          selected3 !== void 0 && /* @__PURE__ */ a3(RelatedLines, { ...{ all: all7, gap: gap2, selected: selected3, related }, traces, row: size2.row })
        ] })
      ] })
    }
  );
}
var DIRECTIONS = { needs: needs2, waits: waits2 };
var LOOKS4 = { rest: rest4, hold: hold4 };
function TaskRow({ item: { icon: sign4, title: title12 }, section: section3, icon: icon2, state: state9, task: task3, isSelected, relation }) {
  const milestone5 = milestoneOf(section3);
  const place9 = isSelected ? selected2 : relation ? `${DIRECTIONS[relation.direction]} ${relation.level === 1 ? first3 : second3}` : "";
  return /* @__PURE__ */ a3(
    "button",
    {
      class: `${row8} ${LOOKS4[SIGNS[sign4][0]] ?? ""} ${place9}`,
      type: "button",
      "data-task": task3,
      "aria-label": `${task3} ${title12}, ${state9}${milestone5 ? `, ${milestone5}` : ""}${relation ? `, ${nameOf5(relation)}` : ""}`,
      "aria-pressed": isSelected,
      children: [
        /* @__PURE__ */ a3(Disc, { icon: sign4 }),
        /* @__PURE__ */ a3("span", { class: text9, children: [
          /* @__PURE__ */ a3("span", { class: title8, children: [
            /* @__PURE__ */ a3(TaskNumber, { task: task3 }),
            " ",
            title12
          ] }),
          /* @__PURE__ */ a3("span", { class: about6, children: [
            /* @__PURE__ */ a3("span", { class: `${state5} ${colorOf(icon2)}`, children: state9 }),
            milestone5 && /* @__PURE__ */ a3("span", { class: milestone3, children: milestone5 })
          ] })
        ] })
      ]
    }
  );
}
function follow2({ top: top5 = 0, tasks: tasks2 = [] }, next3, selected3, free) {
  const places2 = new Map(next3.map((task3, place9) => [task3, place9]));
  let nearest2;
  tasks2.forEach((task3, before4) => {
    const now2 = places2.get(task3);
    if (now2 === void 0) return;
    const isVisible2 = before4 + 1 > top5 && before4 < top5 + free;
    const way = task3 === selected3 && isVisible2 ? -1 : Math.abs(before4 + 0.5 - top5 - free / 2);
    if (!nearest2 || way < nearest2.way) nearest2 = { way, moved: now2 - before4 };
  });
  return top5 + (nearest2?.moved ?? 0);
}
var DOT = 4;
var ROUND = 9;
var BRIDGE = 4;
var placesIn = ({ gap: gap2, row: row13 }) => ({
  x: (lane) => EDGE2 + gap2 * (lane + 0.5),
  y: (index) => row13 * (index + 0.5)
});
function turn(from, to, y3) {
  if (from === to) return `V${y3}`;
  return `V${y3 - ROUND}Q${from} ${y3} ${from + Math.sign(to - from) * ROUND} ${y3}H${to}`;
}
function Lines2(props) {
  const { all: { rows: rows5, lines: lines5, hidden: hidden3 } } = props;
  const { x: x3, y: y3 } = placesIn(props);
  const crossed = /* @__PURE__ */ new Set();
  for (const { lane, ends } of lines5) {
    for (const end3 of ends) {
      const [low2, high] = [Math.min(lane, rows5[end3].lane), Math.max(lane, rows5[end3].lane)];
      for (const pass of rows5[end3].passes) if (low2 < pass && pass < high) crossed.add(`${pass} ${end3}`);
    }
  }
  const more5 = new Set(hidden3.flatMap(({ from, to }) => [from, to]));
  return /* @__PURE__ */ a3("g", { class: all6, children: [
    lines5.map(({ from, lane, start: start2, ends }) => {
      let path3 = `M${x3(lane)} ${y3(start2)}`;
      for (let index = start2 + 1; index < ends.at(-1); index += 1) {
        if (crossed.has(`${lane} ${index}`)) path3 += `V${y3(index) - BRIDGE}M${x3(lane)} ${y3(index) + BRIDGE}`;
      }
      const last2 = ends.at(-1);
      path3 += turn(x3(lane), x3(rows5[last2].lane), y3(last2));
      for (const end3 of ends.slice(0, -1)) {
        path3 += `M${x3(lane)} ${y3(end3) - ROUND}${turn(x3(lane), x3(rows5[end3].lane), y3(end3))}`;
      }
      return /* @__PURE__ */ a3("path", { d: path3 }, from);
    }),
    rows5.map(({ task: task3, lane }, index) => /* @__PURE__ */ a3(Dot, { x: x3(lane), y: y3(index), hasMore: more5.has(task3) }, task3))
  ] });
}
function Dot({ x: x3, y: y3, hasMore }) {
  return /* @__PURE__ */ a3("circle", { class: hasMore ? ring : dot2, cx: x3, cy: y3, r: DOT });
}
function RelatedLines(props) {
  const { all: { rows: rows5 }, selected: selected3, related, traces } = props;
  const { x: x3, y: y3 } = placesIn(props);
  const pathOf = ({ lane, start: start2, end: end3 }) => {
    const [from, way] = [x3(rows5[start2].lane), x3(lane)];
    const side = Math.sign(way - from) * ROUND;
    const begin = side === 0 ? "" : `H${way - side}Q${way} ${y3(start2)} ${way} ${y3(start2) + ROUND}`;
    return `M${from} ${y3(start2)}${begin}${turn(way, x3(rows5[end3].lane), y3(end3))}`;
  };
  const isOf = (one, other2) => one.direction === other2?.direction && one.level === other2.level;
  return /* @__PURE__ */ a3($, { children: [
    RELATIONS.map((relation) => /* @__PURE__ */ a3(
      "g",
      {
        class: `${relation.level === 1 ? strong : further} ${DIRECTIONS[relation.direction]}`,
        children: [
          traces.filter((trace) => isOf(relation, trace.relation)).map((trace) => /* @__PURE__ */ a3("path", { d: pathOf(trace) }, `${trace.start} ${trace.end}`)),
          rows5.map(({ task: task3, lane }, index) => isOf(relation, related.tasks.get(task3)) && /* @__PURE__ */ a3(Dot, { x: x3(lane), y: y3(index), hasMore: false }, task3))
        ]
      },
      nameOf5(relation)
    )),
    rows5.map(({ task: task3, lane }, index) => task3 === selected3 && /* @__PURE__ */ a3("g", { class: chosen, children: /* @__PURE__ */ a3(Dot, { x: x3(lane), y: y3(index), hasMore: false }) }, task3))
  ] });
}

// src/pinch.ts
var SLOP2 = { mouse: 4, touch: 8 };
var MOMENT2 = 80;
var DOUBLE = { time: 320, way: 30 };
var WHEEL = 16e-4;
var PINCH = 0.01;
var LONGEST5 = 120;
var LINE2 = 20;
function followAll(element, mover) {
  const pointers = /* @__PURE__ */ new Map();
  let start2;
  let isMoving = false;
  let hasMoved = false;
  let last2 = [];
  let tap;
  const pointOf = (event) => {
    const { left: left5, top: top5 } = element.getBoundingClientRect();
    return { x: event.clientX - left5, y: event.clientY - top5 };
  };
  const grip = () => {
    const [one, other2 = one] = [...pointers.values()];
    const at5 = { x: (one.x + other2.x) / 2, y: (one.y + other2.y) / 2 };
    return { at: at5, size: Math.max(24, Math.hypot(one.x - other2.x, one.y - other2.y)) };
  };
  const begin = (pull) => {
    isMoving = hasMoved = true;
    tap = void 0;
    for (const id of pointers.keys()) element.setPointerCapture(id);
    mover.onBegin(pull);
  };
  const onDown = (event) => {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    if (pointers.size === 0) {
      hasMoved = false;
      start2 = pointOf(event);
    }
    if (pointers.size === 2) return;
    pointers.set(event.pointerId, pointOf(event));
    last2 = [];
    if (pointers.size === 2) begin();
  };
  const onMove = (event) => {
    if (!pointers.has(event.pointerId)) return;
    const point = pointOf(event);
    if (!isMoving) {
      const slop = event.pointerType === "mouse" ? SLOP2.mouse : SLOP2.touch;
      if (Math.hypot(point.x - start2.x, point.y - start2.y) < slop) return;
      pointers.set(event.pointerId, point);
      return begin({ from: start2, way: { x: point.x - start2.x, y: point.y - start2.y } });
    }
    const before4 = grip();
    pointers.set(event.pointerId, point);
    const now2 = grip();
    mover.onMove(before4.at, now2.at, now2.size / before4.size);
    if (pointers.size > 1) return;
    const time4 = event.timeStamp;
    last2 = [...last2.filter((one) => time4 - one.time < MOMENT2), { time: time4, at: now2.at }];
  };
  const onUp = (event) => {
    if (!pointers.delete(event.pointerId)) return;
    if (pointers.size > 0) return void (last2 = []);
    const time4 = event.timeStamp;
    if (isMoving) {
      isMoving = false;
      const [oldest, newest3] = [last2.find((one) => time4 - one.time < MOMENT2), last2.at(-1)];
      const took = oldest && newest3 ? newest3.time - oldest.time : 0;
      const speed = (axis2) => took > 0 ? (newest3.at[axis2] - oldest.at[axis2]) / took : 0;
      return mover.onEnd({ x: speed("x"), y: speed("y") }, event.type === "pointercancel");
    }
    if (event.type === "pointercancel") return;
    const at5 = pointOf(event);
    const isDouble = tap && time4 - tap.time < DOUBLE.time && Math.hypot(at5.x - tap.at.x, at5.y - tap.at.y) < DOUBLE.way;
    tap = isDouble ? void 0 : { time: time4, at: at5 };
    if (!isDouble) return;
    hasMoved = true;
    mover.onDoubleTap(at5);
  };
  const onClick = (event) => {
    if (!hasMoved || event.detail === 0) return;
    hasMoved = false;
    event.stopPropagation();
    event.preventDefault();
  };
  const onWheel = (event) => {
    event.preventDefault();
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? 1 : LINE2;
    const [x3, y3] = [event.deltaX * unit, event.deltaY * unit];
    const at5 = pointOf(event);
    mover.onBegin();
    if (Math.abs(x3) > Math.abs(y3)) return mover.onMove(at5, { x: at5.x - x3, y: at5.y }, 1);
    if (event.shiftKey) return mover.onMove(at5, { x: at5.x - y3, y: at5.y }, 1);
    const way = Math.max(-LONGEST5, Math.min(LONGEST5, y3));
    mover.onMove(at5, at5, Math.exp(-way * (event.ctrlKey ? PINCH : WHEEL)));
  };
  element.addEventListener("pointerdown", onDown);
  element.addEventListener("pointermove", onMove);
  element.addEventListener("pointerup", onUp);
  element.addEventListener("pointercancel", onUp);
  element.addEventListener("click", onClick, { capture: true });
  element.addEventListener("wheel", onWheel, { passive: false });
  return () => {
    element.removeEventListener("pointerdown", onDown);
    element.removeEventListener("pointermove", onMove);
    element.removeEventListener("pointerup", onUp);
    element.removeEventListener("pointercancel", onUp);
    element.removeEventListener("click", onClick, { capture: true });
    element.removeEventListener("wheel", onWheel);
  };
}

// src/theme.ts
var dark = matchMedia("(prefers-color-scheme: dark)");
var edges = [...document.querySelectorAll('meta[name="theme-color"]')].map((element) => ({
  element,
  part: element.media.includes("dark") ? "dark" : "light",
  normal: element.content
}));
var Colors = class extends Store {
  place = null;
  set = [];
  constructor() {
    super();
    dark.addEventListener("change", () => this.show());
  }
  /**
   * The project that the user has arrived with. Before that, nothing changes. At the Inbox, its theme
   * is what this device has seen last, because nothing is connected to the project.
   */
  arrive(place9) {
    this.place = place9;
    this.show();
  }
  /** The server says which theme a project has, or those that name none. */
  hear(place9, theme) {
    keepTheme(place9, theme);
    if (place9 === this.place || place9 === null) this.show();
  }
  show() {
    const theme = knownTheme(this.place);
    const look = dark.matches ? theme?.dark : theme?.light;
    const { style } = document.documentElement;
    const names4 = Object.keys(look?.colors ?? {}).map((name8) => `--${name8}`);
    for (const name8 of this.set) if (!names4.includes(name8)) style.removeProperty(name8);
    for (const [name8, value] of Object.entries(look?.colors ?? {})) style.setProperty(`--${name8}`, value);
    this.set = names4;
    style.colorScheme = look ? look.is_light ? "light" : "dark" : "";
    for (const { element, part: part6, normal } of edges) element.content = theme?.[part6]?.colors.ground ?? normal;
    this.changed();
  }
};
var colors = new Colors();

// src/graph.tsx
function GraphPage({ isOpen: isOpen2, hasKeys, isReplaced: isReplaced2, project: project2, ...props }) {
  const onKey = _2(void 0);
  const [chosen3, setChosen] = s2(knownGraphMode);
  const isLarge = useMedia(LARGE);
  const mode = chosen3 ?? (isLarge ? "boxes" : "rows");
  const choose = (next3) => {
    keepGraphMode(next3);
    setChosen(next3);
  };
  return /* @__PURE__ */ a3(
    ViewPart,
    {
      ...{ isOpen: isOpen2, hasKeys, isReplaced: isReplaced2, project: project2 },
      name: texts_default.views.graph.web,
      canSwipe: mode === "rows",
      onKey: (event) => onKey.current?.(event),
      children: /* @__PURE__ */ a3(Graph, { ...props, ...{ project: project2, onKey, mode }, onMode: choose })
    }
  );
}
function firstOf(graph, shown) {
  const boxes = new Map(graph.boxes.map((box8) => [box8.task, box8]));
  const there = [...shown.values()].filter(({ item: item4 }) => boxes.has(item4.task));
  const find2 = (is) => there.find(({ item: { icon: icon2 } }) => is(SIGNS[icon2][0], icon2));
  const first5 = find2((look) => look === "you" || look === "bad") ?? find2((look) => look === "working") ?? find2((_3, icon2) => icon2 === "waits_for_turn") ?? find2((look) => look !== "good");
  return first5 ? boxes.get(first5.item.task) : graph.boxes[0];
}
function useArrangement(project2, mark6, finished3, canRead) {
  const [read4, setRead] = s2({ hasFinished: finished3 });
  const [attempt, setAttempt] = s2(0);
  y2(() => {
    if (!canRead || mark6 === void 0) return;
    return ask({ type: "read_graph", project: project2, finished: finished3 }, (answer3) => setRead((last2) => answer3?.type === "graph" ? { graph: answer3.graph, hasFinished: finished3 } : { ...last2, problem: (answer3 && problemIn(answer3)?.[1]) ?? texts_default.connection.no_answer.web }));
  }, [project2, mark6, finished3, canRead, attempt]);
  return [read4, () => setAttempt((last2) => last2 + 1)];
}
var STEP2 = 1.35;
var DOUBLE_TAP = 1.8;
var WAY2 = 90;
var ARROWS2 = {
  ArrowLeft: { x: WAY2, y: 0 },
  ArrowRight: { x: -WAY2, y: 0 },
  ArrowUp: { x: 0, y: WAY2 },
  ArrowDown: { x: 0, y: -WAY2 }
};
function Graph({ isActive, project: project2, isStopped, heard: newestHeard, isCurrent, isOld, onKey, mode, onMode }) {
  const lastHeard = _2(newestHeard);
  if (isActive) lastHeard.current = newestHeard;
  const heard = lastHeard.current;
  const behind3 = _2(null);
  const top5 = _2(null);
  const buttons2 = _2(null);
  const low2 = _2(null);
  const bottom2 = _2(null);
  const handle = _2(void 0);
  const [finished3, setFinished] = useKeptState(`finished ${project2}`, () => false, true);
  const [read4, readAgain] = useArrangement(project2, heard.mark, finished3, isActive && isCurrent && !isStopped);
  const graph = isStopped ? void 0 : read4.graph;
  const shown = A2(() => shownOf(heard), [heard.sections, heard.overview]);
  const [chosen3, setChosen] = useKeptState(`chosen ${project2}`, () => void 0, true);
  const selected3 = graph?.boxes.some(({ task: task3 }) => task3 === chosen3) ? chosen3 : void 0;
  const related = A2(() => relatedTo(selected3, graph?.ways ?? []), [graph, selected3]);
  const first5 = A2(() => graph && firstOf(graph, shown), [graph, shown]);
  const lastMode = _2(mode);
  const hasChanged = _2(false);
  if (lastMode.current !== mode) hasChanged.current = true;
  lastMode.current = mode;
  onKey.current = (event) => {
    if (event.key === "Escape" && selected3 !== void 0) setChosen(void 0);
    else if (!handle.current?.onKey(event)) return;
    event.preventDefault();
  };
  const count7 = heard.sections?.reduce((sum2, one) => sum2 + one.finished.filter(({ task: task3 }) => task3 !== null).length, 0);
  const isReading = finished3 !== read4.hasFinished;
  const text15 = isStopped ? texts_default.plan.stopped.web : graph ? graph.boxes.length === 0 && (read4.hasFinished || !count7 ? texts_default.plan.empty.web : texts_default.graph.all_finished.web) : !isCurrent ? texts_default.graph.not_connected.web : !read4.problem && texts_default.graph.reading.web;
  const chosenOne = selected3 === void 0 ? void 0 : shown.get(keyOf4(selected3, null));
  const around = { behind: behind3, top: top5, low: low2 };
  const modeProps = {
    ...{ isActive, project: project2, isCurrent, isOld, graph, shown, first: first5, chosen: chosen3, selected: selected3, related, handle, around },
    onSelect: setChosen,
    isInstead: hasChanged.current
  };
  const other2 = mode === "rows" ? "boxes" : "rows";
  return /* @__PURE__ */ a3($, { children: [
    mode === "rows" ? /* @__PURE__ */ a3(GraphRows, { ...modeProps }) : /* @__PURE__ */ a3(Boxes, { ...modeProps, buttons: buttons2, bottom: bottom2 }),
    /* @__PURE__ */ a3("div", { ref: behind3, class: `${rowGround} ${behind}` }),
    /* @__PURE__ */ a3("div", { ref: top5, class: top3, children: [
      graph && (!!count7 || graph.boxes.length > 0) && /* @__PURE__ */ a3("div", { class: controls, children: [
        !!count7 && /* @__PURE__ */ a3(
          "button",
          {
            class: `${small} ${control} ${finished2}`,
            type: "button",
            disabled: !isCurrent || isReading,
            onClick: () => setFinished(!finished3),
            children: [
              read4.hasFinished ? "Hide" : "Show",
              " ",
              count7,
              " finished"
            ]
          }
        ),
        /* @__PURE__ */ a3(
          Round,
          {
            name: other2 === "rows" ? texts_default.graph.as_rows_button.web : texts_default.graph.as_boxes_button.web,
            onClick: () => onMode(other2),
            children: other2 === "rows" ? /* @__PURE__ */ a3(RowsIcon, {}) : /* @__PURE__ */ a3(GraphIcon, {})
          }
        )
      ] }),
      read4.problem && isCurrent && !isStopped && /* @__PURE__ */ a3("div", { class: problem5, children: [
        /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: [
          "The graph could not be loaded. ",
          read4.problem
        ] }),
        /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: readAgain, children: texts_default.buttons.try_again })
      ] })
    ] }),
    text15 && /* @__PURE__ */ a3("p", { class: `${empty2} ${COLORS.quiet}`, role: "status", children: text15 }),
    /* @__PURE__ */ a3("div", { ref: low2, class: low, children: [
      mode === "boxes" && graph && graph.boxes.length > 0 && /* @__PURE__ */ a3("div", { ref: buttons2, class: zoom2, children: [
        /* @__PURE__ */ a3(Round, { name: texts_default.graph.zoom_in_button, onClick: () => handle.current?.zoomBy?.(STEP2), children: /* @__PURE__ */ a3(PlusIcon, {}) }),
        /* @__PURE__ */ a3(Round, { name: texts_default.graph.zoom_out_button, onClick: () => handle.current?.zoomBy?.(1 / STEP2), children: /* @__PURE__ */ a3(MinusIcon, {}) }),
        /* @__PURE__ */ a3(Round, { name: texts_default.graph.show_all_button, onClick: () => handle.current?.showAll?.(), children: /* @__PURE__ */ a3(AllIcon, {}) })
      ] }),
      /* @__PURE__ */ a3("div", { ref: bottom2, class: bottom, "aria-live": "polite", children: chosenOne && /* @__PURE__ */ a3(Chosen, { project: project2, task: selected3, ...chosenOne, related }) })
    ] })
  ] });
}
function Boxes(props) {
  const { isActive, project: project2, isCurrent, isOld, graph, shown, first: first5, chosen: chosen3, selected: selected3, related, onSelect, isInstead } = props;
  const { handle, around: { behind: behind3, top: top5, low: low2 }, buttons: buttons2, bottom: bottom2 } = props;
  const surface3 = _2(null);
  const canvas = _2(null);
  const world2 = _2(null);
  const now2 = _2({ graph, selected: selected3, related, isCurrent });
  now2.current = { graph, selected: selected3, related, isCurrent };
  const room2 = _2({ left: 0, top: 0, right: 1, bottom: 1 });
  const corner = _2(void 0);
  const screen = _2({ width: 1, height: 1, rem: 16, line: "", needs: "", waits: "" });
  const placed2 = _2({ boxes: [], scale: 0, cut: /* @__PURE__ */ new Set() });
  const settling = _2(void 0);
  const [seen2] = useKeptState(`graph ${project2}`, () => ({}), true);
  const isWhole = _2(!!seen2.isWhole);
  const back2 = _2({ view: seen2.view, chosen: isInstead ? void 0 : chosen3 });
  const begins = _2(isInstead);
  const moveWorld = () => {
    const { x: x3, y: y3, scale } = camera.now();
    const stretch = scale / placed2.current.scale;
    world2.current.style.transform = `translate(${x3}px, ${y3}px)${stretch === 1 ? "" : ` scale(${stretch})`}`;
  };
  const place9 = () => {
    const { scale } = camera.now();
    placed2.current = { ...placed2.current, scale, cut: /* @__PURE__ */ new Set() };
    placeBoxes(world2.current, placed2.current.boxes, now2.current.graph, scale, screen.current.rem);
    moveWorld();
  };
  const settle = () => {
    const { graph: graph2 } = now2.current;
    if (!graph2 || !world2.current) return;
    const view = camera.now();
    if (view.scale !== placed2.current.scale) place9();
    cutStates(world2.current, placed2.current, (box8) => isVisible(view, box8, sizeOf2(graph2), screen.current));
  };
  const draw3 = () => {
    const { graph: graph2, related: related2, isCurrent: isCurrent2 } = now2.current;
    if (!graph2) return;
    const view = camera.now();
    Object.assign(seen2, { view, isWhole: isWhole.current });
    const { boxes, scale } = placed2.current;
    if (view.scale > scale * STRETCH || view.scale < scale / STRETCH) place9();
    else moveWorld();
    clearTimeout(settling.current);
    settling.current = setTimeout(settle, REST);
    for (const [element, box8] of boxes) {
      if (element.dataset.look !== "working") continue;
      element.toggleAttribute("data-moving", isCurrent2 && isVisible(view, box8, sizeOf2(graph2), screen.current));
    }
    drawWays(canvas.current, related2, view, screen.current);
  };
  const [camera] = s2(() => new Camera(() => newest3.current.draw()));
  const measure = () => {
    const { offsetWidth: width, offsetHeight: height } = surface3.current;
    const { left: x3, top: y3 } = surface3.current.getBoundingClientRect();
    const card6 = bottom2.current.firstElementChild?.getBoundingClientRect().top;
    const end3 = card6 ?? low2.current.getBoundingClientRect().bottom;
    room2.current = { left: 0, top: top5.current.offsetTop + top5.current.offsetHeight, right: width, bottom: end3 - y3 };
    const place10 = buttons2.current?.getBoundingClientRect();
    corner.current = place10 && { x: place10.left - x3, y: place10.top - y3 };
    const { color, borderLeftColor, borderRightColor } = getComputedStyle(canvas.current);
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
    if (rem !== screen.current.rem) placed2.current.scale = 0;
    screen.current = { width, height, rem, line: color, needs: borderLeftColor, waits: borderRightColor };
  };
  const kept = (view) => limit2(view, now2.current.graph, room2.current);
  const zoomed = (view, at5, factor) => {
    const graph2 = now2.current.graph;
    const most2 = largest(sizeOf2(graph2), room2.current);
    return kept(zoom(view, at5, factor, smallest(graph2, room2.current), most2));
  };
  const zoomBy = (factor) => {
    const { graph: graph2, selected: selected4 } = now2.current;
    if (!graph2) return;
    isWhole.current = false;
    const view = camera.now();
    const { left: left5, top: top6, right, bottom: bottom3 } = room2.current;
    const box8 = graph2.boxes.find(({ task: task3 }) => task3 === selected4);
    const isAround = box8 && isVisible(view, box8, sizeOf2(graph2), screen.current);
    const { width, height } = sizeOf2(graph2);
    const at5 = isAround ? placeOf3(view, { x: box8.x + width / 2, y: box8.y + height / 2 }) : { x: (left5 + right) / 2, y: (top6 + bottom3) / 2 };
    const next3 = zoomed(view, at5, factor);
    camera.glide(isAround ? reveal(next3, box8, sizeOf2(graph2), room2.current) : next3);
  };
  const showAll = () => {
    if (!graph) return;
    isWhole.current = true;
    camera.glide(whole2(graph, room2.current, corner.current));
  };
  const show = (box8, isAtOnce = false) => {
    const { graph: graph2 } = now2.current;
    const view = camera.now();
    const next3 = reveal(view, box8, sizeOf2(graph2), room2.current);
    if (next3.x === view.x && next3.y === view.y) return;
    isWhole.current = false;
    if (isAtOnce) camera.put(next3);
    else camera.glide(next3);
  };
  const newest3 = _2({ draw: draw3, measure, kept, zoomed });
  newest3.current = { draw: draw3, measure, kept, zoomed };
  d2(() => {
    if (!isActive) return;
    const boxes = new Map(graph?.boxes.map((box8) => [`${box8.task}`, box8]));
    const elements = [...world2.current.querySelectorAll("[data-task]")];
    placed2.current = { boxes: elements.map((element) => [element, boxes.get(element.dataset.task)]), scale: 0, cut: /* @__PURE__ */ new Set() };
    measure();
    camera.request();
  });
  const before4 = _2(void 0);
  d2(() => {
    const last2 = before4.current;
    before4.current = graph;
    const { view: earlier2 } = back2.current;
    if (graph && earlier2) {
      back2.current.view = void 0;
      return camera.put(isWhole.current ? whole2(graph, room2.current, corner.current) : zoomed(earlier2, { x: 0, y: 0 }, 1));
    }
    if (!graph || !last2) {
      if (graph && first5) camera.put(startAt(first5, sizeOf2(graph), graph, room2.current));
      return;
    }
    if (isWhole.current) return camera.put(whole2(graph, room2.current, corner.current));
    const view = camera.now();
    const next3 = follow3(view, last2, graph, selected3, room2.current);
    camera.put(zoomed(next3, { x: 0, y: 0 }, 1));
  }, [graph]);
  d2(() => {
    const box8 = graph?.boxes.find(({ task: task3 }) => task3 === selected3);
    const wasChosen = box8 && box8.task === back2.current.chosen;
    if (box8) back2.current.chosen = void 0;
    if (box8 && !wasChosen) show(box8, begins.current);
    begins.current = false;
  }, [selected3]);
  d2(() => {
    if (!isActive) return;
    const update = () => {
      newest3.current.measure();
      const { graph: graph2 } = now2.current;
      if (graph2) {
        const view = camera.now();
        camera.put(isWhole.current ? whole2(graph2, room2.current, corner.current) : newest3.current.zoomed(view, { x: 0, y: 0 }, 1));
      }
    };
    const observer = new ResizeObserver(update);
    for (const element of [surface3, behind3, top5]) observer.observe(element.current);
    const forget2 = colors.listen(update);
    return () => {
      observer.disconnect();
      forget2();
      camera.end();
    };
  }, [isActive]);
  d2(() => {
    const stop5 = followAll(surface3.current, {
      onBegin: () => {
        camera.end();
        isWhole.current = false;
      },
      onMove: (from, to, factor) => {
        if (!now2.current.graph) return;
        const { zoomed: zoomed2, kept: kept2 } = newest3.current;
        const view = zoomed2(camera.now(), from, factor);
        camera.put(kept2({ ...view, x: view.x + to.x - from.x, y: view.y + to.y - from.y }));
      },
      onEnd: (speed) => now2.current.graph && camera.push(speed, (view) => newest3.current.kept(view)),
      onDoubleTap: (at5) => {
        if (!now2.current.graph) return;
        isWhole.current = false;
        camera.glide(newest3.current.zoomed(camera.now(), at5, DOUBLE_TAP));
      }
    });
    return () => {
      stop5();
      camera.end();
      clearTimeout(settling.current);
    };
  }, []);
  handle.current = {
    zoomBy,
    showAll,
    onKey: (event) => {
      const arrow = ARROWS2[event.key];
      if (!graph) return false;
      if (arrow) {
        isWhole.current = false;
        const { x: x3, y: y3, scale } = camera.now();
        camera.glide(kept({ scale, x: x3 + arrow.x, y: y3 + arrow.y }));
      } else if (event.key === "+" || event.key === "=") zoomBy(STEP2);
      else if (event.key === "-") zoomBy(1 / STEP2);
      else if (event.key === "0") showAll();
      else return false;
      return true;
    }
  };
  const boxOf = (target) => {
    const element = target instanceof Element ? target.closest("[data-task]") : null;
    return graph?.boxes.find(({ task: task3 }) => `${task3}` === element?.dataset.task);
  };
  return /* @__PURE__ */ a3(
    "div",
    {
      ref: surface3,
      class: `${surface} ${isOld ? old : ""}`,
      onClick: ({ target }) => onSelect(boxOf(target)?.task),
      onFocusIn: ({ target }) => {
        const box8 = target instanceof Element && target.matches(":focus-visible") && boxOf(target);
        if (box8) show(box8);
      },
      children: [
        /* @__PURE__ */ a3("canvas", { ref: canvas, class: ways, "aria-hidden": "true" }),
        /* @__PURE__ */ a3("div", { ref: world2, class: `${world} ${selected3 === void 0 ? "" : selecting}`, children: graph?.boxes.map(({ task: task3 }) => {
          const one = shown.get(keyOf4(task3, null));
          return one && /* @__PURE__ */ a3(Box2, { ...one, task: task3, isSelected: task3 === selected3, relation: related.tasks.get(task3) }, task3);
        }) })
      ]
    }
  );
}
function Round({ name: name8, onClick, children }) {
  return /* @__PURE__ */ a3(
    "button",
    {
      class: `${small} ${control}`,
      type: "button",
      "aria-label": name8,
      title: name8,
      onClick,
      children
    }
  );
}
var DIRECTIONS2 = { needs, waits };
var LOOKS5 = {
  good: good3,
  bad: bad6,
  working: working5,
  you: you4,
  rest: rest3,
  hold: hold3
};
function Box2({ item: { icon: sign4, title: title12 }, section: section3, icon: icon2, state: state9, task: task3, isSelected, relation }) {
  const [look] = SIGNS[sign4];
  const milestone5 = milestoneOf(section3);
  const place9 = isSelected ? selected : relation ? `${DIRECTIONS2[relation.direction]} ${relation.level === 1 ? first2 : second2}` : "";
  return /* @__PURE__ */ a3(
    "button",
    {
      class: `${box6} ${LOOKS5[look]} ${milestone5 ? named : ""} ${place9}`,
      type: "button",
      "data-task": task3,
      "data-look": look,
      "data-named": !!milestone5,
      "aria-label": `${task3} ${title12}, ${state9}${milestone5 ? `, ${milestone5}` : ""}${relation ? `, ${nameOf5(relation)}` : ""}`,
      "aria-pressed": isSelected,
      children: [
        /* @__PURE__ */ a3("span", { class: strip }),
        /* @__PURE__ */ a3("span", { class: only2, children: task3 }),
        /* @__PURE__ */ a3("span", { class: text8, children: [
          /* @__PURE__ */ a3("span", { class: title7, "data-title": true, children: [
            /* @__PURE__ */ a3("span", { class: icon, children: /* @__PURE__ */ a3(Disc, { icon: sign4 }) }),
            /* @__PURE__ */ a3("span", { class: number3, children: /* @__PURE__ */ a3(TaskNumber, { task: task3 }) }),
            " ",
            title12
          ] }),
          /* @__PURE__ */ a3("span", { class: `${state4} ${colorOf(icon2)}`, children: state9 })
        ] }),
        milestone5 && /* @__PURE__ */ a3("span", { class: milestone2, children: milestone5 })
      ]
    }
  );
}
function Chosen({ project: project2, task: task3, item: item4, section: section3, icon: icon2, state: state9, related }) {
  const milestone5 = milestoneOf(section3);
  return /* @__PURE__ */ a3(PageLink, { class: card4, to: { project: project2, view: "graph", task: task3 }, children: [
    /* @__PURE__ */ a3(Disc, { icon: item4.icon }),
    /* @__PURE__ */ a3("span", { class: about5, children: [
      /* @__PURE__ */ a3("b", { children: [
        /* @__PURE__ */ a3(TaskNumbers, { tasks: [task3] }),
        item4.title
      ] }),
      milestone5 && /* @__PURE__ */ a3("span", { class: COLORS.quiet, children: milestone5 }),
      /* @__PURE__ */ a3("span", { class: `${does} ${colorOf(icon2)}`, children: state9 }),
      /* @__PURE__ */ a3(Legend, { related }),
      /* @__PURE__ */ a3("span", { class: more3, children: texts_default.graph.details_button.web })
    ] })
  ] });
}
function Legend({ related }) {
  if (related.tasks.size === 0) return null;
  const [needs4, needsMore] = countOf(related, "needs");
  const [waits5, waitsMore] = countOf(related, "waits");
  return /* @__PURE__ */ a3("span", { class: legend, children: [
    needs4 > 0 && /* @__PURE__ */ a3("span", { class: needs, children: [
      "Needs ",
      needs4,
      needsMore > 0 && /* @__PURE__ */ a3("i", { children: [
        " +",
        needsMore,
        " more"
      ] })
    ] }),
    /* Between the words for screen readers. */
    " ",
    waits5 > 0 && /* @__PURE__ */ a3("span", { class: waits, children: [
      waits5,
      " ",
      waits5 === 1 ? "waits" : "wait",
      " for it",
      waitsMore > 0 && /* @__PURE__ */ a3("i", { children: [
        " +",
        waitsMore,
        " more"
      ] })
    ] })
  ] });
}
var sizeOf2 = (graph) => ({ width: graph.box_width, height: graph.box_height });
function isVisible(view, box8, size2, { width, height }) {
  const start2 = placeOf3(view, box8);
  const end3 = placeOf3(view, { x: box8.x + size2.width, y: box8.y + size2.height });
  return end3.x > 0 && end3.y > 0 && start2.x < width && start2.y < height;
}
function follow3(view, last2, next3, selected3, room2) {
  const boxes = new Map(next3.boxes.map((box8) => [box8.task, box8]));
  const middle4 = { x: (room2.left + room2.right) / 2, y: (room2.top + room2.bottom) / 2 };
  let nearest2;
  for (const from2 of last2.boxes) {
    const to2 = boxes.get(from2.task);
    if (!to2) continue;
    const at5 = placeOf3(view, { x: from2.x + last2.box_width / 2, y: from2.y + last2.box_height / 2 });
    const way = from2.task === selected3 ? -1 : Math.hypot(at5.x - middle4.x, at5.y - middle4.y);
    if (!nearest2 || way < nearest2.way) nearest2 = { way, from: from2, to: to2 };
  }
  if (!nearest2) return view;
  const { from, to } = nearest2;
  return {
    scale: view.scale,
    x: view.x + (from.x - to.x) * CELL.x * view.scale,
    y: view.y + (from.y - to.y) * CELL.y * view.scale
  };
}
var TITLE2 = 0.9375;
var LINE3 = 1.32;
var READABLE = 0.62;
var LEAST = 8;
var NAME = 0.8;
var NAME_LINE = 1.15;
function placeBoxes(world2, boxes, graph, scale, rem) {
  const width = graph.box_width * CELL.x * scale;
  const height = graph.box_height * CELL.y * scale;
  const usual = TITLE2 * rem;
  const isLarge = scale >= READABLE;
  let size2 = isLarge ? "large" : "small";
  let font = isLarge ? usual * Math.min(1, scale) : Math.min(Math.max(LEAST + 1, usual * scale), height * 0.62);
  const line9 = font * (isLarge ? LINE3 : 1.2);
  if (font < LEAST || width < font * 7) {
    font = Math.min(height * 0.72, width * 0.3);
    size2 = font < LEAST ? "none" : "least";
  }
  const free = height - (isLarge ? 9 * Math.min(1, scale) : 4);
  const linesIn = (room2) => Math.max(1, Math.floor(room2 / line9));
  const name8 = Math.max(LEAST, font * NAME);
  const fewer = linesIn(free - name8 * NAME_LINE);
  const hasNames = size2 === "large" && fewer > 1;
  const { style } = world2;
  world2.dataset.size = size2;
  world2.toggleAttribute("data-names", hasNames);
  style.setProperty("--width", `${width}px`);
  style.setProperty("--height", `${height}px`);
  style.setProperty("--font", `${font}px`);
  style.setProperty("--line", `${line9}px`);
  style.setProperty("--lines", `${linesIn(free)}`);
  style.setProperty("--lines-named", `${hasNames ? fewer : linesIn(free)}`);
  style.setProperty("--name", `${name8}px`);
  style.setProperty("--name-line", `${name8 * NAME_LINE}px`);
  for (const [element, { x: x3, y: y3 }] of boxes) {
    element.style.transform = `translate(${x3 * CELL.x * scale}px, ${y3 * CELL.y * scale}px)`;
  }
}
var STRETCH = 1.3;
var REST = 100;
function cutStates(world2, { boxes, cut }, isShown) {
  if (world2.dataset.size !== "large") return;
  const [lines5, named2] = ["--lines", "--lines-named"].map((key2) => Number(world2.style.getPropertyValue(key2)));
  const line9 = parseFloat(world2.style.getPropertyValue("--line"));
  const elements = boxes.filter(([element, box8]) => !cut.has(element) && isShown(box8)).map(([element]) => element);
  const titles = elements.map((element) => element.querySelector("[data-title]").offsetHeight);
  elements.forEach((element, index) => {
    cut.add(element);
    const all7 = element.dataset.named === "true" ? named2 : lines5;
    element.style.setProperty("--below", `${Math.max(1, all7 - Math.round(titles[index] / line9))}`);
  });
}
var ARROW = { length: 9, half: 5 };
var ROUND2 = 9;
var LEVELS = {
  1: { thick: 3.5, least: 1.6, alpha: 1 },
  2: { thick: 2.2, least: 1.1, alpha: 0.65 }
};
var OTHERS = { thick: 2, least: 0, alpha: 0.3 };
function drawWays(canvas, { layers }, view, screen) {
  const { width, height } = screen;
  const ratio = devicePixelRatio;
  const [wide4, high] = [Math.round(width * ratio), Math.round(height * ratio)];
  if (canvas.width !== wide4) canvas.width = wide4;
  if (canvas.height !== high) canvas.height = high;
  const context = canvas.getContext("2d");
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  const { scale } = view;
  const thick = Math.max(0.35, Math.min(1.3, scale));
  const [length, half] = [ARROW.length * thick, ARROW.half * thick];
  for (const { relation, ways: ways2 } of layers) {
    const look = relation ? LEVELS[relation.level] : OTHERS;
    context.strokeStyle = context.fillStyle = relation ? screen[relation.direction] : screen.line;
    context.lineWidth = Math.max(look.least, look.thick * thick);
    context.globalAlpha = layers.length === 1 ? 1 : look.alpha;
    context.beginPath();
    const arrows = new Path2D();
    for (const way of ways2) {
      const points = way.points.map(([x3, y3], index) => {
        const part6 = index === 0 ? 0 : index === way.points.length - 1 ? 1 : 0.5;
        return placeOf3(view, { x: x3 + part6, y: y3 + 0.5 });
      });
      const [first5, last2] = [points[0], points.at(-1)];
      const [low2, up2] = [Math.max(first5.y, last2.y), Math.min(first5.y, last2.y)];
      if (last2.x < -length || first5.x > width + length || low2 < -length || up2 > height + length) continue;
      if (way.arrives) {
        arrows.moveTo(last2.x, last2.y);
        arrows.lineTo(last2.x - length, last2.y - half);
        arrows.lineTo(last2.x - length, last2.y + half);
        arrows.closePath();
        last2.x -= length * 0.8;
      }
      context.moveTo(first5.x, first5.y);
      points.slice(1, -1).forEach((corner, index) => {
        const [from, to] = [points[index], points[index + 2]];
        const way2 = (one) => Math.abs(one.x - corner.x) + Math.abs(one.y - corner.y);
        context.arcTo(corner.x, corner.y, to.x, to.y, Math.min(ROUND2 * scale, way2(from) / 2, way2(to) / 2));
      });
      context.lineTo(last2.x, last2.y);
    }
    context.stroke();
    context.fill(arrows);
  }
  context.globalAlpha = 1;
}

// src/answers.ts
var isOpen = ({ status: status2 }) => status2 !== "planned" && status2 !== "closed";
function hasNew(idea, seen2) {
  const last2 = seen2[idea.id];
  return isOpen(idea) && last2 !== void 0 && idea.answered_at > last2;
}
function seenWith(ideas, seen2, shown) {
  const next3 = {};
  for (const { id, answered_at, changed_at } of ideas) {
    const last2 = seen2[id] ?? Math.max(answered_at, changed_at);
    next3[id] = id === shown ? Math.max(last2, answered_at) : last2;
  }
  const isSame3 = Object.keys(seen2).length === ideas.length && ideas.every(({ id }) => seen2[id] === next3[id]);
  return isSame3 ? seen2 : next3;
}
var waitingIdeas = (ideas, seen2) => (
  // As long as the architect is asked, the agent goes on by itself.
  ideas.filter((idea) => idea.waits || idea.status !== "asks_architect" && hasNew(idea, seen2)).length
);

// src/drafted.ts
var newestOf = ({ planned: planned3 }) => Math.max(0, ...planned3.map(({ task: task3 }) => task3));
var seenNow = (drafted) => ({
  parts: (drafted.draft?.parts ?? []).map(({ key: key2, mark: mark6, title: title12 }) => ({ key: key2, mark: mark6, title: title12 })),
  planned: newestOf(drafted)
});
function seenAfter(seen2, drafted) {
  if (!seen2) return seenNow(drafted);
  const planned3 = newestOf(drafted);
  return planned3 > seen2.planned ? { parts: [], planned: planned3 } : seen2;
}
function changeOf(part6, seen2) {
  if (seen2.parts.length === 0) return void 0;
  const old4 = seen2.parts.find(({ key: key2 }) => key2 === part6.key);
  if (!old4) return "new";
  return old4.mark === part6.mark ? void 0 : "changed";
}
var removedFrom = (parts3, seen2) => seen2.parts.filter(({ key: key2 }) => !parts3.some((part6) => part6.key === key2)).map(({ title: title12 }) => title12);

// src/dots.module.css
var dots = "dots_dots";

// src/dots.tsx
function Dots() {
  return /* @__PURE__ */ a3("span", { class: dots, "aria-hidden": "true", children: [
    /* @__PURE__ */ a3("i", {}),
    /* @__PURE__ */ a3("i", {}),
    /* @__PURE__ */ a3("i", {})
  ] });
}

// src/handed-over.module.css
var handOver = "handed_over_handOver";
var line5 = "handed_over_line";
var deciding = "handed_over_deciding";
var advice2 = "handed_over_advice";
var failed4 = "handed_over_failed";
var chat = "handed_over_chat";

// src/message.module.css
var message2 = "message_message";
var first4 = "message_first";
var you5 = "message_you";
var bubble2 = "message_bubble";
var architect3 = "message_architect";
var head4 = "message_head";
var name6 = "message_name";
var connected = "message_connected";
var foot = "message_foot";
var failed5 = "message_failed";
var again = "message_again";
var about7 = "message_about";
var unfinished2 = "message_unfinished";
var part5 = "message_part";
var options = "message_options";
var star = "message_star";
var answer = "message_answer";
var deciding2 = "message_deciding";
var report2 = "message_report";

// src/handed-over.tsx
var TOO_SOON = 500;
var decidingSince = (state9) => state9?.type === "deciding" ? state9.since : void 0;
var decidingWords = (project2) => project2 && startsRuns(project2) ? texts_default.architect.decides : texts_default.architect.waiting;
function useArchitect({ project: project2, state: state9, what: what2, about: about9, isThere, decision: decision2 }) {
  const { canSend, isStaying, stay } = decision2;
  const since = decidingSince(state9);
  const [asked, setAsked] = s2();
  y2(() => setAsked(void 0), [since]);
  const takeBack = () => {
    setAsked(void 0);
    if (since !== void 0) void stay(void 0, { type: "take_back", project: project2.id, what: what2, since });
  };
  const isAsking = asked !== void 0 && asked.since === since;
  const question2 = isAsking && /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: texts_default.questions.take_back }, "ask"),
    /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: () => setAsked(void 0), children: texts_default.questions.no_wait }, "wait"),
    /* @__PURE__ */ a3(
      "button",
      {
        class: bad2,
        type: "button",
        disabled: !canSend,
        onClick: () => Date.now() - asked.at > TOO_SOON && takeBack(),
        children: texts_default.questions.yes_take_back
      },
      "stop"
    )
  ] });
  if (since === void 0) {
    const line10 = isThere && /* @__PURE__ */ a3(
      "button",
      {
        class: handOver,
        type: "button",
        disabled: !canSend,
        onClick: () => void stay(about9, { type: "hand_over", project: project2.id, what: what2 }),
        children: isStaying ? texts_default.buttons.sending.web : texts_default.buttons.hand_over
      },
      "architect"
    );
    return { line: line10, question: question2 };
  }
  const stopsMore = state9?.type === "deciding" && state9.stops_more;
  const line9 = /* @__PURE__ */ a3("div", { class: line5, children: [
    /* @__PURE__ */ a3(Deciding, { project: project2, since }),
    /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        disabled: !canSend,
        onClick: () => stopsMore ? setAsked({ since, at: Date.now() }) : takeBack(),
        children: isStaying ? texts_default.buttons.sending.web : texts_default.buttons.take_back
      }
    )
  ] }, "architect");
  return { line: line9, question: question2 };
}
function Deciding({ project: project2, since }) {
  const thinks = startsRuns(project2);
  return /* @__PURE__ */ a3("div", { class: `${deciding} ${thinks ? `${working4} ${architect}` : ""}`, children: [
    thinks ? /* @__PURE__ */ a3(Dots, {}) : /* @__PURE__ */ a3("span", { "aria-hidden": "true", children: "○" }),
    /* @__PURE__ */ a3("p", { children: [
      /* @__PURE__ */ a3("span", { class: text, role: "status", children: decidingWords(project2) }),
      /* @__PURE__ */ a3(ElapsedTime, { time: { type: "since", at: since }, after: ", " })
    ] })
  ] });
}
function Outcome({ state: state9 }) {
  switch (state9?.type) {
    case "left_to_user":
      return /* @__PURE__ */ a3("section", { class: advice2, children: [
        /* @__PURE__ */ a3("h2", { class: label, children: texts_default.question_pane.left_to_you }),
        /* @__PURE__ */ a3(Markdown, { blocks: state9.advice })
      ] });
    case "failed":
      return /* @__PURE__ */ a3("div", { class: failed4, children: /* @__PURE__ */ a3(Problem, { isWarning: true, children: state9.why }) });
    default:
      return null;
  }
}
function WhereDecided({ state: state9, chat: chat2 }) {
  if (decidingSince(state9) === void 0) return null;
  return /* @__PURE__ */ a3(PageLink, { class: `${key} ${chat}`, to: chat2, children: texts_default.architect.read_decision_button.web });
}
function AnswerLink({ to, question: question2 }) {
  const isDeciding = decidingSince(question2?.architect) !== void 0;
  return /* @__PURE__ */ a3(PageLink, { class: `${answer} ${isDeciding ? deciding2 : ""}`, to, children: isDeciding ? texts_default.architect.decides_button.web : texts_default.conversation.answer_button });
}

// src/idea-sheet.module.css
var parts2 = "idea_sheet_parts";
var link6 = "idea_sheet_link";
var asks = "idea_sheet_asks";
var answer2 = "idea_sheet_answer";
var deciding3 = "idea_sheet_deciding";
var decision = "idea_sheet_decision";
var tick = "idea_sheet_tick";
var small4 = "idea_sheet_small";
var misfit = "idea_sheet_misfit";
var task2 = "idea_sheet_task";
var number4 = "idea_sheet_number";
var text10 = "idea_sheet_text";
var mark3 = "idea_sheet_mark";
var changed2 = "idea_sheet_changed";
var gone3 = "idea_sheet_gone";
var reference = "idea_sheet_reference";
var planned = "idea_sheet_planned";
var close2 = "idea_sheet_close";

// src/idea-sheet.tsx
var tasksIn = (count7) => count7 === 1 ? "1 task" : `${count7} tasks`;
var countIn = (parts3) => parts3.filter(({ number: number5 }) => number5 !== null).length;
var needsAnswer = ({ architect: architect7 }) => decidingSince(architect7) === void 0;
function PartLinks({ place: place9, talk: talk3 }) {
  const { questions: questions2 = [], decisions = [], drafted } = talk3;
  const [first5] = questions2;
  const { draft, planned: planned3 = [] } = drafted ?? {};
  const all7 = { ...place9, part: "all" };
  return /* @__PURE__ */ a3("nav", { class: parts2, "aria-label": texts_default.ideas.parts.web, children: [
    first5 && /* @__PURE__ */ a3(
      PageLink,
      {
        class: `${link6} ${questions2.some(needsAnswer) ? asks : ""}`,
        to: questions2.length === 1 ? { ...place9, question: { work: null, id: first5.id } } : all7,
        children: [
          "Questions ",
          questions2.length
        ]
      }
    ),
    /* @__PURE__ */ a3(PageLink, { class: link6, to: all7, children: [
      "Decisions ",
      decisions.length
    ] }),
    draft && /* @__PURE__ */ a3(PageLink, { class: link6, to: { ...place9, part: "draft" }, children: [
      "Draft ",
      countIn(draft.parts)
    ] }),
    !draft && planned3.length > 0 && /* @__PURE__ */ a3(PageLink, { class: link6, to: { ...place9, part: "draft" }, children: [
      "In the plan ",
      planned3.length
    ] })
  ] });
}
var TOO_SOON2 = 500;
function IdeaSheet(props) {
  const { frame: frame2, project: project2, place: place9, part: part6, idea, talk: talk3, seen: seen2, onTold } = props;
  const { questions: questions2 = [], decisions = [], drafted } = talk3;
  const isCurrent = props.isCurrent && !!drafted;
  const isOpen2 = !!idea && idea.status !== "closed" && idea.status !== "planned";
  const { isSending, isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4 } = useDecision({ ...props, isCurrent }, isOpen2, {
    stopped: texts_default.ideas.stopped_deciding.web,
    over: !idea ? texts_default.ideas.not_in_project.web : idea.status === "planned" ? texts_default.ideas.is_planned : texts_default.ideas.is_closed,
    noAnswer: texts_default.ideas.no_answer.web
  });
  const draft = drafted?.draft;
  const [read4, setRead] = s2(draft?.mark);
  y2(() => {
    if (read4 === void 0) setRead(draft?.mark);
  }, [draft?.mark]);
  const hasChanged = !!draft && read4 !== void 0 && read4 !== draft.mark;
  const fits = !!draft && draft.misfit === null;
  const canPlan = fits && !hasChanged;
  const [asked, setAsked] = s2();
  const asking = asked?.what === "plan" && !canPlan ? void 0 : asked?.what;
  y2(() => {
    if (asked?.what === "plan" && !canPlan) setAsked(void 0);
  }, [canPlan]);
  const ask5 = (what2) => setAsked({ what: what2, at: Date.now() });
  const content6 = _2(null);
  const start2 = _2(null);
  const isThere = _2(part6 !== "draft");
  d2(() => {
    if (isThere.current || !start2.current) return;
    isThere.current = true;
    if (content6.current?.scrollTop === 0) start2.current.scrollIntoView();
  }, [drafted]);
  const { idea: id } = place9;
  const decide2 = (what2) => {
    const about9 = { type: "idea", id, has_draft: true };
    const own4 = { project: project2.id, idea: id };
    setAsked(void 0);
    if (what2 === "plan") {
      if (draft) void send4(about9, "Planned", { type: "plan_idea", ...own4, draft: draft.mark }, () => {
      });
      return;
    }
    const request2 = { type: what2 === "rest" ? "decide_rest" : "close_idea", ...own4 };
    if (what2 === "rest") onTold();
    void send4(void 0, "", request2, () => {
    });
  };
  const questionsOf = {
    rest: [
      texts_default.questions.decide_rest,
      texts_default.questions.no_go_on,
      texts_default.questions.yes_decide_rest
    ],
    plan: [
      `Put this draft into the plan? This ends the discussion: it adds ${tasksIn(countIn(draft?.parts ?? []))} to the plan and closes questions that are still open. Then the planner prepares the tasks.`,
      texts_default.questions.no_go_on,
      texts_default.questions.yes_plan_idea
    ],
    close: [texts_default.questions.close_idea, texts_default.questions.no_keep_open, texts_default.questions.yes_close_idea]
  };
  const [text15, no, yes] = asking ? questionsOf[asking] : [];
  const why2 = !isCurrent ? texts_default.deciding.not_connected.web : notice5 || (hasChanged ? texts_default.notices.draft_changed.web : "");
  const buttons2 = asked && asking ? /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { role: "alert", children: text15 }, "ask"),
    /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: () => setAsked(void 0), children: no }, "no"),
    /* @__PURE__ */ a3(
      "button",
      {
        class: go,
        type: "button",
        disabled: !canSend,
        onClick: () => Date.now() - asked.at > TOO_SOON2 && decide2(asking),
        children: yes
      },
      "yes"
    )
  ] }) : /* @__PURE__ */ a3($, { children: [
    hasChanged ? /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        onClick: () => {
          setRead(draft?.mark);
          start2.current?.scrollIntoView();
        },
        children: texts_default.buttons.read_again.web
      },
      "again"
    ) : /* @__PURE__ */ a3("button", { class: key, type: "button", disabled: !canSend, onClick: () => ask5("rest"), children: isSending ? texts_default.buttons.sending.web : texts_default.ideas.decide_rest_button.web }, "rest"),
    fits && /* @__PURE__ */ a3("button", { class: go, type: "button", disabled: !canSend || !canPlan, onClick: () => ask5("plan"), children: texts_default.ideas.accept_button }, "plan")
  ] });
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    /* @__PURE__ */ a3("p", { class: hasChanged && isCurrent ? COLORS.warning : COLORS.quiet, role: "status", children: why2 }, "why"),
    !isOver2 && buttons2
  ] });
  return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: "idea", name: texts_default.ideas.sheet_title.web, actions: actions2, content: content6, isPlaceKept: true, children: [
    /* @__PURE__ */ a3("h1", { class: title2, children: idea?.title ?? texts_default.ideas.unnamed.web }),
    questions2.length > 0 && /* @__PURE__ */ a3(Questions, { ...{ project: project2, place: place9, questions: questions2 } }),
    drafted ? /* @__PURE__ */ a3(Decisions, { decisions }) : /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: talk3.problem ?? texts_default.ideas.not_here.web }),
    drafted && /* @__PURE__ */ a3(Draft, { place: place9, drafted, seen: seen2, start: start2 }),
    isOpen2 && /* @__PURE__ */ a3("button", { class: `${key} ${close2}`, type: "button", disabled: !canSend, onClick: () => ask5("close"), children: texts_default.ideas.close_button.web })
  ] });
}
function Questions({ project: project2, place: place9, questions: questions2 }) {
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: [
      "Open questions ",
      questions2.length
    ] }),
    questions2.map((question2) => /* @__PURE__ */ a3("div", { class: box4, children: [
      question2.parts.map((part6, index) => /* @__PURE__ */ a3(Markdown, { blocks: part6.text }, index)),
      /* @__PURE__ */ a3(
        PageLink,
        {
          class: `${answer2} ${needsAnswer(question2) ? "" : deciding3}`,
          to: { ...place9, question: { work: null, id: question2.id } },
          children: needsAnswer(question2) ? texts_default.ideas.answer_button : decidingWords(project2)
        }
      )
    ] }, question2.id))
  ] });
}
function Decisions({ decisions }) {
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: [
      "Decisions ",
      decisions.length > 0 && decisions.length
    ] }),
    decisions.length === 0 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.ideas.no_decisions.web }),
    /* @__PURE__ */ a3("ul", { children: decisions.map(({ text: text15, who: who2 }, index) => /* @__PURE__ */ a3("li", { class: decision, children: [
      /* @__PURE__ */ a3("span", { class: `${tick} ${COLORS.good}`, children: "✓" }),
      /* @__PURE__ */ a3(Markdown, { blocks: text15 }),
      /* @__PURE__ */ a3("p", { class: small4, children: [
        "(",
        who2,
        ")"
      ] })
    ] }, index)) })
  ] });
}
function Draft({ place: place9, drafted: { draft, planned: planned3 }, seen: seen2, start: start2 }) {
  const removed3 = draft && seen2 ? removedFrom(draft.parts, seen2) : [];
  return /* @__PURE__ */ a3($, { children: [
    draft && /* @__PURE__ */ a3("section", { ref: start2, class: part, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: [
        "Draft: ",
        tasksIn(countIn(draft.parts))
      ] }),
      draft.misfit !== null && /* @__PURE__ */ a3("div", { class: misfit, children: /* @__PURE__ */ a3(Problem, { role: "alert", children: [
        /* @__PURE__ */ a3("p", { children: [
          "It does not fit the plan any more: ",
          draft.misfit,
          "."
        ] }),
        /* @__PURE__ */ a3("p", { children: texts_default.ideas.ask_for_new_draft })
      ] }) }),
      /* @__PURE__ */ a3("ul", { children: [
        draft.parts.map((part6) => /* @__PURE__ */ a3(Part3, { place: place9, part: part6, change: seen2 && changeOf(part6, seen2) }, part6.key)),
        removed3.map((title12, index) => /* @__PURE__ */ a3("li", { class: `${box4} ${task2} ${gone3}`, children: [
          /* @__PURE__ */ a3("span", { class: `${number4} ${COLORS.bad}`, children: "–" }),
          /* @__PURE__ */ a3("h3", { class: item, children: [
            title12,
            " ",
            /* @__PURE__ */ a3("span", { class: `${mark3} ${COLORS.bad}`, children: "(removed)" })
          ] })
        ] }, `removed ${index}`))
      ] })
    ] }),
    planned3.length > 0 && /* @__PURE__ */ a3("section", { ref: draft ? void 0 : start2, class: part, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: [
        "In the plan: ",
        tasksIn(planned3.length)
      ] }),
      /* @__PURE__ */ a3("ul", { children: planned3.map((one) => /* @__PURE__ */ a3(Planned, { place: place9, ...one }, one.task)) })
    ] })
  ] });
}
function Planned({ place: place9, task: task3, title: title12 }) {
  return /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(PageLink, { class: `${row4} ${opens} ${planned}`, to: { ...place9, task: task3 }, children: [
    /* @__PURE__ */ a3("b", { children: [
      "#",
      task3
    ] }),
    " ",
    /* @__PURE__ */ a3("span", { children: title12 })
  ] }) });
}
function Part3({ place: place9, part: part6, change: change2 }) {
  const { number: number5, title: title12, milestone: milestone5, after: after2, text: text15 } = part6;
  return /* @__PURE__ */ a3("li", { class: `${box4} ${number5 === null ? "" : task2}`, children: [
    number5 !== null && /* @__PURE__ */ a3("span", { class: number4, children: number5 }),
    /* @__PURE__ */ a3("h3", { class: item, children: [
      number5 === null && "Milestone: ",
      title12,
      change2 && /* @__PURE__ */ a3($, { children: [
        " ",
        /* @__PURE__ */ a3("span", { class: `${mark3} ${change2 === "new" ? COLORS.good : changed2}`, children: [
          "(",
          change2,
          ")"
        ] })
      ] })
    ] }),
    milestone5 !== null && /* @__PURE__ */ a3("p", { class: small4, children: [
      "in ",
      milestone5
    ] }),
    after2.length > 0 && /* @__PURE__ */ a3("p", { class: small4, children: [
      "after",
      " ",
      after2.map((one, index) => /* @__PURE__ */ a3($, { children: [
        index > 0 && (index === after2.length - 1 ? " and " : ", "),
        /* @__PURE__ */ a3(Reference, { place: place9, to: one })
      ] }, index))
    ] }),
    /* @__PURE__ */ a3("div", { class: text10, children: /* @__PURE__ */ a3(Markdown, { blocks: text15 }) })
  ] });
}
function Reference({ place: place9, to }) {
  switch (to.type) {
    case "draft":
      return /* @__PURE__ */ a3($, { children: to.number });
    case "plan":
      return /* @__PURE__ */ a3(PageLink, { class: reference, to: { ...place9, task: to.task }, label: `Task ${to.task} of the plan`, children: [
        "#",
        to.task
      ] });
    case "missing":
      return /* @__PURE__ */ a3($, { children: "a task that does not exist" });
  }
}

// src/ideas.module.css
var page5 = "ideas_page";
var above3 = "ideas_above";
var coming3 = "ideas_coming";
var middle2 = "ideas_middle";
var list5 = "ideas_list";
var top4 = "ideas_top";
var new3 = "ideas_new";
var hint3 = "ideas_hint";
var heading3 = "ideas_heading";
var others = "ideas_others";
var rows2 = "ideas_rows";
var row9 = "ideas_row";
var waits3 = "ideas_waits";
var name7 = "ideas_name";
var line6 = "ideas_line";
var label2 = "ideas_label";
var state6 = "ideas_state";
var working6 = "ideas_working";
var you6 = "ideas_you";
var good4 = "ideas_good";
var bad7 = "ideas_bad";
var architect4 = "ideas_architect";
var works = "ideas_works";
var answered = "ideas_answered";
var planned2 = "ideas_planned";
var age = "ideas_age";
var unsent2 = "ideas_unsent";
var failed6 = "ideas_failed";
var closed = "ideas_closed";

// src/architect.module.css
var line7 = "architect_line";
var time3 = "architect_time";
var stop4 = "architect_stop";
var question = "architect_question";
var ended2 = "architect_ended";

// src/stopping.ts
var ENDED = texts_default2.notices.architect_ended;
function stepOf2(stopping, since) {
  if (!stopping || stopping.since === since) return stopping?.step;
  if (stopping.step === "sends" || stopping.step === "stops") return void 0;
  return "ended";
}

// src/architect.tsx
var TOO_SOON3 = 500;
var LONG_ENOUGH = 1e4;
function ArchitectLine({ place: place9, who: who2, architectSince: since, thinks }) {
  const [stopping, setStopping] = s2();
  const step2 = stepOf2(stopping, since);
  const hasEnded = step2 === "ended";
  y2(() => {
    if (!hasEnded) return;
    const timer4 = setTimeout(() => setStopping(void 0), LONG_ENOUGH);
    return () => clearTimeout(timer4);
  }, [hasEnded]);
  const question2 = _2(null);
  d2(() => {
    if (step2 === "asks") question2.current?.scrollIntoView({ block: "nearest" });
  }, [step2]);
  const stop5 = async (asked) => {
    const sent2 = { since: asked.since, step: "sends" };
    setStopping(sent2);
    const idea = typeof place9.idea === "number" ? place9.idea : null;
    const request2 = { type: "stop_architect", project: place9.project, idea, since: asked.since };
    const problem9 = await carryOut(request2, texts_default.connection.no_answer_try_again.web);
    setStopping((now2) => {
      if (now2 !== sent2) return now2;
      return problem9 === void 0 ? { ...sent2, step: "stops" } : { ...sent2, step: "failed", problem: problem9 };
    });
  };
  const isBusy = step2 === "sends" || step2 === "stops";
  return /* @__PURE__ */ a3($, { children: [
    since !== null && /* @__PURE__ */ a3("div", { class: `${line7} ${thinks ? `${working4} ${architect}` : ""}`, children: [
      thinks ? /* @__PURE__ */ a3(Dots, {}) : /* @__PURE__ */ a3("span", { "aria-hidden": "true", children: "○" }),
      /* @__PURE__ */ a3("p", { children: [
        /* @__PURE__ */ a3("span", { class: text, role: "status", children: thinks ? texts_default.architect.thinking : texts_default.architect.waiting }),
        /* @__PURE__ */ a3(Time, { since }, since)
      ] }),
      step2 !== "asks" && /* @__PURE__ */ a3(
        "button",
        {
          class: stop4,
          type: "button",
          "aria-label": texts_default.architect.stop_label.web,
          disabled: isBusy,
          onClick: () => setStopping({ since, step: "asks", at: Date.now() }),
          children: isBusy ? texts_default.architect.stopping.web : texts_default.conversation.stop_button
        }
      )
    ] }),
    stopping && step2 === "asks" && /* @__PURE__ */ a3("div", { ref: question2, class: question, children: [
      /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: [
        "Stop the architect? Its answer is lost",
        who2 && `, and ${who2} goes on without the advice`,
        "."
      ] }),
      /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: () => setStopping(void 0), children: texts_default.questions.no_wait }),
      /* @__PURE__ */ a3(
        "button",
        {
          class: bad2,
          type: "button",
          onClick: () => Date.now() - (stopping.at ?? 0) > TOO_SOON3 && void stop5(stopping),
          children: texts_default.questions.yes_stop_architect
        }
      )
    ] }),
    hasEnded && /* @__PURE__ */ a3("p", { class: ended2, role: "status", children: ENDED }),
    step2 === "failed" && /* @__PURE__ */ a3("p", { class: `can-select ${ended2} ${COLORS.bad}`, role: "alert", children: stopping?.problem })
  ] });
}
function Time({ since }) {
  const [, tick2] = s2(0);
  y2(() => {
    const timer4 = setInterval(() => tick2((count7) => count7 + 1), 1e3);
    return () => clearInterval(timer4);
  }, []);
  return /* @__PURE__ */ a3("span", { class: time3, children: durationOf(since) });
}

// src/between.ts
function placeImages(messages, images4) {
  const places2 = /* @__PURE__ */ new Map();
  for (const image5 of images4) {
    const last2 = messages.filter(({ id }) => id <= image5.after).at(-1)?.id ?? 0;
    places2.set(last2, [...places2.get(last2) ?? [], image5]);
  }
  return places2;
}

// src/message.tsx
var NAMES = {
  user: texts_default.conversation.you,
  planner: texts_default.conversation.planner,
  agent: texts_default.conversation.connected_agent,
  architect: texts_default.conversation.architect
};
var TO_ARCHITECT = texts_default.conversation.to_architect;
var LOOKS6 = {
  user: you5,
  agent: connected,
  architect: architect3
};
function Bubble({ from, name: name8, at: at5, isFirst: isFirst2, foot: foot2, children }) {
  return /* @__PURE__ */ a3("div", { class: `${message2} ${LOOKS6[from] ?? ""} ${isFirst2 ? first4 : ""}`, children: [
    /* @__PURE__ */ a3("div", { class: bubble2, children: [
      isFirst2 && /* @__PURE__ */ a3("p", { class: head4, children: [
        /* @__PURE__ */ a3("span", { class: name6, children: name8 ?? NAMES[from] }),
        " ",
        at5 !== void 0 && /* @__PURE__ */ a3("time", { children: timeOf2(at5) })
      ] }),
      children
    ] }),
    foot2 && /* @__PURE__ */ a3("div", { class: foot, children: foot2 })
  ] });
}
function ReportIcon({ icon: icon2 }) {
  if (!icon2) return /* @__PURE__ */ a3("span", { children: "·" });
  const [, Drawing] = SIGNS[icon2];
  return /* @__PURE__ */ a3("span", { class: colorOf(icon2), children: /* @__PURE__ */ a3(Drawing, {}) });
}
function Said({ place: place9, agent: agent2, message: message3, isFirst: isFirst2, answer: answer3, state: state9 }) {
  const { from, at: at5, text: text15, asks: asks2, answers, images: images4 } = message3;
  if (from.type === "report") {
    return /* @__PURE__ */ a3("div", { class: report2, children: [
      /* @__PURE__ */ a3(ReportIcon, { icon: from.icon }),
      /* @__PURE__ */ a3(Markdown, { blocks: text15 }),
      /* @__PURE__ */ a3("time", { children: timeOf2(at5) })
    ] });
  }
  const name8 = message3.for_architect ? from.type === "user" ? TO_ARCHITECT : `${agent2} asks the architect` : message3.who ?? (from.type === "planner" ? agent2 : void 0);
  return /* @__PURE__ */ a3(Bubble, { from: from.type, name: name8, at: at5, isFirst: isFirst2, foot: state9, children: [
    answers && /* @__PURE__ */ a3("p", { class: about7, children: [
      "To: ",
      answers
    ] }),
    /* @__PURE__ */ a3(Pictures, { above: place9, images: images4 }),
    text15.length > 0 && /* @__PURE__ */ a3(Markdown, { blocks: text15 }),
    asks2.map((part6, index) => /* @__PURE__ */ a3("div", { class: part5, children: [
      asks2.length > 1 && /* @__PURE__ */ a3("h2", { class: label, children: [
        "Question ",
        index + 1,
        " of ",
        asks2.length
      ] }),
      /* @__PURE__ */ a3(Markdown, { blocks: part6.text }),
      /* @__PURE__ */ a3("ol", { class: options, children: part6.options.map((option3, index2) => /* @__PURE__ */ a3("li", { children: [
        /* @__PURE__ */ a3(Markdown, { blocks: option3.title }),
        option3.is_recommended && /* @__PURE__ */ a3("span", { class: star, children: texts_default.conversation.recommended.web })
      ] }, index2)) })
    ] }, index)),
    message3.is_unfinished && /* @__PURE__ */ a3("p", { class: unfinished2, children: texts_default.conversation.unfinished.web }),
    answer3
  ] });
}
var UNKNOWN = texts_default.conversation.maybe_arrived.web;
function OnItsWay({ told, isFirst: isFirst2, unknown: unknown2 = UNKNOWN, onTakeBack }) {
  const { phase, text: text15, images: images4, at: at5, problem: problem9 } = told;
  const blocks = A2(() => blocksOf(saidIn(text15)), [text15]);
  const again2 = /* @__PURE__ */ a3("button", { class: again, type: "button", onClick: onTakeBack, children: texts_default.conversation.write_again_button });
  const foot2 = {
    waiting: "○ Sending",
    sending: "○ Sending",
    sent: "✓ Sent",
    failed: /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("p", { class: failed5, role: "alert", children: [
        "✗ Not sent: ",
        problem9
      ] }),
      again2
    ] }),
    unknown: /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("p", { class: failed5, role: "alert", children: [
        "? No answer. ",
        unknown2
      ] }),
      again2
    ] })
  };
  return /* @__PURE__ */ a3(Bubble, { from: "user", name: questionIn(text15) === void 0 ? void 0 : TO_ARCHITECT, at: at5, isFirst: isFirst2, foot: foot2[phase], children: [
    /* @__PURE__ */ a3(UnsentPictures, { images: images4 }),
    blocks.length > 0 && /* @__PURE__ */ a3(Markdown, { blocks })
  ] });
}
function Growing({ name: name8, blocks, isFirst: isFirst2 }) {
  return /* @__PURE__ */ a3(Bubble, { from: "planner", name: name8, isFirst: isFirst2, children: /* @__PURE__ */ a3(Markdown, { blocks }) });
}

// src/talk.module.css
var page6 = "talk_page";
var middle3 = "talk_middle";
var list6 = "talk_list";
var content4 = "talk_content";
var talk2 = "talk_talk";
var images3 = "talk_images";
var hint4 = "talk_hint";
var day = "talk_day";
var does2 = "talk_does";
var waits4 = "talk_waits";
var newest2 = "talk_newest";

// src/attach.module.css
var add = "attach_add";
var input2 = "attach_input";
var menu = "attach_menu";
var row10 = "attach_row";
var preview = "attach_preview";
var open7 = "attach_open";
var image3 = "attach_image";
var remove = "attach_remove";

// src/attach.tsx
var isTouch = () => matchMedia("(pointer: coarse)").matches;
var keepFocus = (event) => event.preventDefault();
function AttachButton({ onAdd }) {
  const button8 = _2(null);
  const menu2 = _2(null);
  const photos = _2(null);
  const camera = _2(null);
  const choose = (input3) => {
    menu2.current?.hidePopover?.();
    const release4 = hold();
    const over = () => {
      release4();
      input3.removeEventListener("change", over);
      input3.removeEventListener("cancel", over);
      removeEventListener("pointerdown", over, true);
    };
    input3.addEventListener("change", over);
    input3.addEventListener("cancel", over);
    addEventListener("pointerdown", over, true);
    input3.click();
  };
  const open9 = () => {
    const element = menu2.current;
    if (!isTouch() || !element.togglePopover) return choose(photos.current);
    const { left: left5, top: top5 } = button8.current.getBoundingClientRect();
    element.style.left = `${left5}px`;
    element.style.bottom = `${innerHeight - top5 + 8}px`;
    element.togglePopover();
  };
  const take2 = ({ currentTarget }) => {
    const files4 = [...currentTarget.files ?? []];
    currentTarget.value = "";
    onAdd(files4);
  };
  const name8 = texts_default.attaching.add_button.web;
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(
      "button",
      {
        ref: button8,
        class: add,
        type: "button",
        "aria-label": name8,
        title: name8,
        onMouseDown: keepFocus,
        onClick: open9,
        children: /* @__PURE__ */ a3(ImageIcon, {})
      }
    ),
    /* @__PURE__ */ a3("div", { ref: menu2, class: menu, popover: "auto", role: "group", "aria-label": name8, children: [
      /* @__PURE__ */ a3("button", { type: "button", onMouseDown: keepFocus, onClick: () => choose(photos.current), children: [
        /* @__PURE__ */ a3(ImageIcon, {}),
        texts_default.attaching.photos_button.web
      ] }),
      /* @__PURE__ */ a3("button", { type: "button", onMouseDown: keepFocus, onClick: () => choose(camera.current), children: [
        /* @__PURE__ */ a3(CameraIcon, {}),
        texts_default.attaching.camera_button.web
      ] })
    ] }),
    /* @__PURE__ */ a3("input", { ref: photos, class: input2, type: "file", accept: "image/*", multiple: true, onChange: take2 }),
    /* @__PURE__ */ a3("input", { ref: camera, class: input2, type: "file", accept: "image/*", capture: "environment", onChange: take2 })
  ] });
}
function Previews({ images: images4, onOpen, onRemove }) {
  const row13 = _2(null);
  const count7 = _2(images4.length);
  y2(() => {
    if (images4.length > count7.current) row13.current?.scrollTo({ left: row13.current.scrollWidth });
    count7.current = images4.length;
  }, [images4.length]);
  if (images4.length === 0) return null;
  return /* @__PURE__ */ a3("ul", { ref: row13, class: row10, "data-sideways": true, "aria-label": texts_default.attaching.images.web, children: images4.map(({ key: key2, name: name8 }) => {
    const url = urlOf(key2);
    return /* @__PURE__ */ a3("li", { class: preview, children: [
      /* @__PURE__ */ a3(
        "button",
        {
          class: open7,
          type: "button",
          "aria-label": `Open ${name8}`,
          onMouseDown: keepFocus,
          onClick: () => onOpen(key2),
          children: url ? /* @__PURE__ */ a3("img", { class: image3, src: url, alt: "" }) : /* @__PURE__ */ a3("span", { class: image3, children: name8 })
        }
      ),
      /* @__PURE__ */ a3(
        "button",
        {
          class: remove,
          type: "button",
          "aria-label": `Remove ${name8}`,
          title: texts_default.buttons.remove.web,
          onMouseDown: keepFocus,
          onClick: () => onRemove(key2),
          children: /* @__PURE__ */ a3("span", { children: /* @__PURE__ */ a3(CrossIcon, {}) })
        }
      )
    ] }, key2);
  }) });
}
var hasFiles = (data) => !!data?.types.includes("Files");
function useGiven(place9, onAdd) {
  const newest3 = _2(onAdd);
  newest3.current = onAdd;
  y2(() => {
    const element = place9.current;
    const isOpen2 = () => !element.closest("[inert]") && !document.querySelector("dialog[open]");
    const onPaste = (event) => {
      const { clipboardData } = event;
      if (!isOpen2() || !hasFiles(clipboardData) || clipboardData.types.includes("text/plain")) return;
      event.preventDefault();
      newest3.current([...clipboardData.files]);
    };
    const mark6 = (isOver2) => element.toggleAttribute("data-dropping", isOver2);
    const onDrag = (event) => {
      if (!hasFiles(event.dataTransfer)) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "copy";
      mark6(true);
    };
    const onLeave = ({ relatedTarget }) => !element.contains(relatedTarget) && mark6(false);
    const onDrop = (event) => {
      mark6(false);
      if (!hasFiles(event.dataTransfer)) return;
      event.preventDefault();
      newest3.current([...event.dataTransfer.files]);
    };
    addEventListener("paste", onPaste);
    element.addEventListener("dragover", onDrag);
    element.addEventListener("dragleave", onLeave);
    element.addEventListener("drop", onDrop);
    return () => {
      mark6(false);
      removeEventListener("paste", onPaste);
      element.removeEventListener("dragover", onDrag);
      element.removeEventListener("dragleave", onLeave);
      element.removeEventListener("drop", onDrop);
    };
  }, []);
}

// src/write.module.css
var write2 = "write_write";
var field2 = "write_field";
var title9 = "write_title";
var send2 = "write_send";
var toArchitect = "write_toArchitect";
var gone4 = "write_gone";

// src/write.tsx
var TO_ARCHITECT2 = texts_default.text_boxes.title_for_architect;
function Write({ place: place9, outbox, field: field3, page: page11, isCurrent, label: label3, architect: architect7, isAsked, why: why2, onSend }) {
  const { text: text15, images: images4, isReady } = outbox;
  const isEmpty2 = !text15.trim() && images4.length === 0;
  const isLong = outbox.isTooLong;
  const problem9 = isLong ? texts_default.text_boxes.too_long.web : outbox.problem;
  const isForArchitect = questionIn(text15) !== void 0;
  const refusal = isCurrent ? refusalOf(text15, architect7, isAsked) : void 0;
  const canSend = isCurrent && !isEmpty2 && !isLong && isReady && !refusal;
  const add3 = (files4) => outbox.add(files4);
  useGiven(page11, add3);
  const notice5 = !isReady ? texts_default.text_boxes.preparing_images.web : isEmpty2 || isCurrent ? refusal ?? why2(isForArchitect) : texts_default.connection.cannot_send.web;
  return /* @__PURE__ */ a3(
    "form",
    {
      class: write2,
      onSubmit: (event) => {
        event.preventDefault();
        if (canSend) onSend();
      },
      children: [
        /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "alert", children: problem9 }),
        /* @__PURE__ */ a3("p", { class: COLORS.quiet, role: "status", children: notice5 }),
        /* @__PURE__ */ a3("div", { class: field2, children: [
          /* @__PURE__ */ a3(
            TextField,
            {
              field: field3,
              look: `${message} ${isForArchitect ? architect2 : ""}`,
              value: text15,
              placeholder: label3,
              label: isForArchitect ? TO_ARCHITECT2 : label3,
              onChange: (text16) => outbox.write(text16),
              onKeyDown: (event) => {
                if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey) || event.isComposing) return;
                event.preventDefault();
                event.currentTarget.form?.requestSubmit();
              },
              above: /* @__PURE__ */ a3(
                Previews,
                {
                  images: images4,
                  onOpen: (key2) => goTo({ ...place9, unsent: key2 }),
                  onRemove: (key2) => outbox.remove(key2)
                }
              ),
              start: /* @__PURE__ */ a3(AttachButton, { onAdd: add3 }),
              button: /* @__PURE__ */ a3(
                "button",
                {
                  class: `${send2} ${isEmpty2 ? gone4 : ""} ${isForArchitect ? toArchitect : ""}`,
                  "aria-label": texts_default.buttons.send.web,
                  title: texts_default.text_boxes.send_button.web,
                  "aria-keyshortcuts": "Control+Enter Meta+Enter",
                  disabled: !canSend,
                  onMouseDown: (event) => event.preventDefault(),
                  children: /* @__PURE__ */ a3(SendIcon, {})
                }
              )
            }
          ),
          /* @__PURE__ */ a3("p", { class: title9, role: "status", children: isForArchitect && TO_ARCHITECT2 })
        ] })
      ]
    }
  );
}
function waitingFor({ state: state9, planning: planning2, problem: problem9, held_by_limits }, to) {
  const isArchitect = to === "architect";
  const idea = isArchitect ? void 0 : to;
  const [who2, isWorking] = isArchitect ? ["architect", false] : idea ? ["agent", idea.isWorking] : ["planner", planning2];
  if (state9 === "paused" || state9 === "stopped") {
    const until = `The project is ${state9}.`;
    return isWorking && state9 === "paused" ? `${until} The ${who2} still ends its turn, and answers new messages when the project goes on.` : `${until} You can write, and the ${who2} answers when the project goes on.`;
  }
  if (isWorking) return "";
  if (problem9) return `The ${who2} cannot answer because of a problem: ${problem9}`;
  if (isArchitect) return "";
  const limit3 = held_by_limits?.find(({ planner, ideas }) => idea ? ideas.some((id) => id === idea.id) : planner);
  return limit3 ? `${limit3.text}.` : "";
}

// src/talk.tsx
var GROUP = 5 * 60 * 1e3;
function isFirst(last2, from, at5, who2 = null) {
  return last2?.from.type !== from || last2.for_architect || last2.who !== who2 || at5 - last2.at >= GROUP || dayOf(last2.at) !== dayOf(at5);
}
var isQuestion = ({ text: text15 }) => questionIn(text15) !== void 0;
var isOnItsWay = ({ phase }) => phase !== "failed" && phase !== "unknown";
function Talk(props) {
  const { place: place9, name: name8, speaker, isActive, status: status2, isOld, conversation, outbox, missing, isNew: isBegun, open: open9, answer: answer3 } = props;
  const { isReadUnknown, unknown: unknown2, closed: closed2 } = props;
  useStore(conversation);
  useStore(outbox);
  const { messages, images: images4, read: read4, does: does3, writing, architectSince } = conversation;
  const isCurrent = status2[0] === "good";
  const isByUser = messages?.filter((message3) => message3.for_architect).at(-1)?.from.type === "user";
  const told = A2(() => notIn(messages ?? [], outbox.told), [messages, outbox.told]);
  d2(() => outbox.settle(messages ?? []), [messages, outbox.told]);
  const page11 = _2(null);
  const title12 = _2(null);
  const list9 = _2(null);
  const content6 = _2(null);
  const field3 = _2(null);
  useKeyboard(page11);
  useCovered({ page: page11, title: title12 });
  d2(() => {
    if (!isActive || !outbox.wantsFocus || !field3.current) return;
    outbox.wantsFocus = false;
    focusEnd(field3.current);
  });
  const [isAtEnd, toEnd] = useFollowing(list9, content6, `talk ${name8}`);
  const [seen2] = useKeptState(`seen ${name8}`, () => ({ current: 0 }));
  const last2 = messages?.at(-1);
  d2(() => {
    if (isAtEnd) seen2.current = last2?.id ?? 0;
  }, [isAtEnd, last2]);
  const isNew = ({ id, from }) => id > seen2.current && from.type !== "user" && from.type !== "report";
  const hasNew2 = !isAtEnd && (writing.length > 0 || !!messages?.some(isNew));
  const talk3 = _2(null);
  const isSending = _2(false);
  d2(() => {
    if (!isSending.current) return;
    isSending.current = false;
    const way = talk3.current?.lastElementChild?.offsetHeight ?? 0;
    if (isCalm()) return;
    talk3.current?.animate([{ transform: `translateY(${way}px)` }, { transform: "none" }], {
      duration: 130,
      easing: EASE
    });
  }, [told]);
  const isShown = !missing;
  const said2 = A2(
    () => messages && /* @__PURE__ */ a3(Messages, { ...{ place: place9, speaker, messages, images: images4, open: open9, answer: answer3, read: read4, isReadUnknown }, hasLater: told.length > 0 }),
    [messages, images4, open9, read4, told.length > 0]
  );
  const isEmpty2 = (messages?.length === 0 || isBegun) && images4.length === 0 && told.length === 0 && writing.length === 0;
  return /* @__PURE__ */ a3("main", { ref: page11, class: page6, children: [
    props.bar(title12),
    /* @__PURE__ */ a3("div", { class: middle3, children: [
      /* @__PURE__ */ a3("div", { ref: list9, class: `${list6} ${isOld ? old : ""}`, children: /* @__PURE__ */ a3("div", { ref: content6, class: content4, children: [
        missing,
        isShown && !messages && !isBegun && (isCurrent || status2[0] === "quiet") && /* @__PURE__ */ a3(TalkShape, {}),
        isShown && isEmpty2 && !does3 && /* @__PURE__ */ a3("p", { class: hint4, children: props.hint }),
        isShown && /* @__PURE__ */ a3("div", { ref: talk3, class: talk2, children: [
          said2,
          told.map((one, index) => /* @__PURE__ */ a3(
            OnItsWay,
            {
              told: one,
              isFirst: index === 0 ? isFirst(last2, "user", one.at) || isQuestion(one) : isQuestion(one) || isQuestion(told[index - 1]),
              unknown: unknown2,
              onTakeBack: () => {
                outbox.takeBack(one.key);
                field3.current?.focus();
              }
            },
            `told ${one.key}`
          ))
        ] }),
        isShown && writing.length > 0 && /* @__PURE__ */ a3(
          Growing,
          {
            name: speaker.name,
            blocks: writing,
            isFirst: told.length > 0 || isFirst(last2, "planner", Date.now())
          }
        ),
        isShown && isCurrent && does3 && /* @__PURE__ */ a3("p", { class: `${does2} ${working4}`, role: "status", children: [
          /* @__PURE__ */ a3(Dots, {}),
          /* @__PURE__ */ a3("span", { class: text, children: does3 })
        ] }),
        isShown && isCurrent && /* @__PURE__ */ a3(ArchitectLine, { ...{ place: place9, architectSince }, who: isByUser ? void 0 : speaker.who, thinks: props.thinks }),
        isShown && isCurrent && props.end
      ] }) }),
      hasNew2 && /* @__PURE__ */ a3("button", { class: newest2, type: "button", onClick: toEnd, children: texts_default.conversation.to_new_button.web })
    ] }),
    isShown && (closed2 ?? /* @__PURE__ */ a3(
      Write,
      {
        ...{ place: place9, outbox, field: field3, page: page11 },
        label: props.architect?.is_there ? props.invitation : props.shortInvitation,
        architect: props.architect,
        isAsked: architectSince !== null || !isBegun && told.some((one) => isOnItsWay(one) && isQuestion(one)),
        why: props.why,
        isCurrent: isCurrent && (props.isReady ?? !!messages),
        onSend: () => {
          props.onTell?.();
          outbox.tell(props.newest ?? last2?.id ?? 0);
          isSending.current = true;
          toEnd();
        }
      }
    ))
  ] });
}
function Messages({ place: place9, speaker, messages, images: images4, open: open9, answer: answer3, read: read4, isReadUnknown, hasLater }) {
  const lastOwn = messages.filter(({ from }) => from.type === "user").at(-1)?.id;
  const stateOf4 = ({ id, from, for_architect }) => {
    if (from.type !== "user" || for_architect) return void 0;
    if (isReadUnknown) return id === messages.at(-1).id && !hasLater ? "✓ Sent" : void 0;
    if (id > read4) return "✓ Sent";
    return id === lastOwn && !hasLater ? "✓✓ Read" : void 0;
  };
  const places2 = placeImages(messages, images4);
  const after2 = (id) => {
    const row13 = places2.get(id);
    return row13 && /* @__PURE__ */ a3("div", { class: images3, children: /* @__PURE__ */ a3(SeenPictures, { above: place9, images: row13.map(({ id: id2, file: file3 }) => ({ key: id2, file: file3 })), by: speaker.who }) }, `images ${id}`);
  };
  return /* @__PURE__ */ a3($, { children: [
    after2(0),
    messages.map((message3, index) => {
      const last2 = messages[index - 1];
      const startsDay = !last2 || dayOf(last2.at) !== dayOf(message3.at);
      const said2 = /* @__PURE__ */ a3(
        Said,
        {
          place: place9,
          agent: speaker.name,
          message: message3,
          isFirst: message3.for_architect || isFirst(last2, message3.from.type, message3.at, message3.who),
          answer: message3.asks.length > 0 && open9.has(message3.id) && answer3(message3.id),
          state: stateOf4(message3)
        },
        message3.id
      );
      const day2 = startsDay && /* @__PURE__ */ a3("h2", { class: day, children: dayName(message3.at) }, `day ${message3.id}`);
      return [day2, said2, after2(message3.id)];
    })
  ] });
}

// src/ideas.tsx
var AGENT = { name: texts_default.conversation.agent_of_idea, who: "the agent" };
var STOPPED = texts_default.ideas.stopped.web;
function useSeenIdeas(project2, ideas, shown) {
  const [seen2, setSeen] = s2(() => knownSeen(project2));
  const [isVisible2, setVisible] = s2(() => document.visibilityState === "visible");
  y2(() => {
    const update = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  const now2 = A2(
    () => ideas ? seenWith(ideas, seen2, isVisible2 ? shown : void 0) : seen2,
    [ideas, seen2, isVisible2, shown]
  );
  y2(() => {
    if (now2 === seen2) return;
    keepSeen(project2, now2);
    setSeen(now2);
  }, [now2]);
  return now2;
}
function IdeasPage(props) {
  const { id, idea, heard, seen: seen2, isActive, isCovered, view, isOld } = props;
  const { project: project2, ideas } = heard;
  const page11 = _2(null);
  const title12 = _2(null);
  const list9 = _2(null);
  useCovered({ page: page11, title: title12 });
  useKeptScroll(list9, `ideas ${id}`, void 0, true);
  const isStopped = project2?.state === "stopped";
  const here2 = { project: id, isIdeas: true, view };
  const fresh = outboxOf(id, "new");
  useStore(fresh);
  y2(() => fresh.find(ideas ?? []), [ideas, fresh.told]);
  const begunHere = _2(void 0);
  const { begun } = fresh;
  d2(() => {
    if (begun === void 0 || !isActive || isCovered) return;
    fresh.begun = void 0;
    if (idea !== "new") return;
    begunHere.current = begun;
    goOver({ ...here2, idea: begun });
  }, [begun, isActive, isCovered]);
  if (idea !== "new" && idea !== begunHere.current) begunHere.current = void 0;
  const isDone = ({ status: status2 }) => status2 === "planned" || status2 === "closed";
  const open9 = ideas?.filter((idea2) => !isDone(idea2)) ?? [];
  const others2 = ideas?.filter(isDone) ?? [];
  const rows5 = (some2) => /* @__PURE__ */ a3("ul", { class: rows2, children: some2.map((one) => /* @__PURE__ */ a3(
    Row2,
    {
      project: id,
      idea: one,
      isNew: hasNew(one, seen2),
      words: heard.ideaWork?.find(({ id: id2 }) => id2 === one.id)?.words
    },
    one.id
  )) });
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("main", { ref: page11, class: page5, inert: idea !== void 0, children: [
      /* @__PURE__ */ a3(BarRow, { bar: title12 }),
      /* @__PURE__ */ a3("div", { class: middle2, children: /* @__PURE__ */ a3("div", { ref: list9, class: `${list5} ${isOld ? old : ""}`, children: [
        ideas && /* @__PURE__ */ a3("div", { class: top4, children: [
          /* @__PURE__ */ a3("h2", { class: heading3, children: texts_default.ideas.open_ideas.web }),
          /* @__PURE__ */ a3(PageLink, { class: new3, to: { ...here2, idea: "new" }, onOpen: () => fresh.wantsFocus = true, children: [
            /* @__PURE__ */ a3(PlusIcon, {}),
            " ",
            texts_default.ideas.new_button,
            " ",
            /* @__PURE__ */ a3(Unsent, { outbox: fresh })
          ] })
        ] }),
        !ideas && isStopped && /* @__PURE__ */ a3("p", { class: hint3, children: STOPPED }),
        ideas?.length === 0 && /* @__PURE__ */ a3("p", { class: hint3, children: texts_default.ideas.no_ideas.web }),
        open9.length > 0 && rows5(open9),
        others2.length > 0 && /* @__PURE__ */ a3("h2", { class: `${heading3} ${others}`, children: texts_default.ideas.planned_and_closed }),
        others2.length > 0 && rows5(others2)
      ] }) })
    ] }),
    idea !== void 0 && /* @__PURE__ */ a3(
      IdeaPage,
      {
        ...props,
        idea,
        isBegunHere: begunHere.current !== void 0
      },
      begunHere.current !== void 0 ? "new" : idea
    )
  ] });
}
function Unsent({ outbox }) {
  useStore(outbox);
  return outbox.hasUnsent ? /* @__PURE__ */ a3("span", { class: `${unsent2} ${COLORS.warning}`, children: texts_default.ideas.unsent.web }) : null;
}
function stateOf3({ status: status2 }, isNew, words2 = "works") {
  switch (status2) {
    case "works":
      return [`● ${words2}`, works];
    case "asks_architect":
      return ["● asks architect", architect4];
    case "failed":
      return ["✗ failed", bad7];
    case "asks":
      return ["? asks you", you6];
    case "planned":
      return ["✓ planned", good4];
    case "closed":
      return ["– closed", ""];
    default:
      if (isNew) return ["● new answer", answered];
      return status2 === "draft" ? ["○ draft", answered] : ["○ open", ""];
  }
}
function Row2({ project: project2, idea, isNew, words: words2 }) {
  const [state9, color] = stateOf3(idea, isNew, words2);
  return /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(
    PageLink,
    {
      class: `${row9} ${idea.waits ? waits3 : ""} ${idea.status === "works" ? working6 : ""}`,
      to: { project: project2, isIdeas: true, idea: idea.id },
      children: [
        /* @__PURE__ */ a3("span", { class: name7, children: idea.title }),
        " ",
        /* @__PURE__ */ a3("span", { class: `${label2} ${state6} ${color}`, children: state9 }),
        " ",
        /* @__PURE__ */ a3("span", { class: line6, children: [
          idea.questions > 0 && /* @__PURE__ */ a3("span", { class: `${label2} ${you6}`, children: [
            "Questions ",
            idea.questions
          ] }),
          " ",
          idea.decisions > 0 && /* @__PURE__ */ a3("span", { class: label2, children: [
            "Decisions ",
            idea.decisions
          ] }),
          " ",
          idea.planned > 0 && /* @__PURE__ */ a3("span", { class: `${label2} ${planned2}`, children: [
            "In the plan ",
            idea.planned
          ] }),
          " ",
          /* @__PURE__ */ a3(Unsent, { outbox: outboxOf(project2, idea.id) }),
          " ",
          /* @__PURE__ */ a3("span", { class: age, children: ageOf2(idea.changed_at) })
        ] })
      ]
    }
  ) });
}
function IdeaPage(props) {
  const { id, idea, heard, talk: talk3, isActive, isBegunHere, view, status: status2, isOld, areLimitsOld, onTell } = props;
  const { project: project2, ideas } = heard;
  const [comes] = s2(() => isActive && mayMove());
  const place9 = { project: id, isIdeas: true, idea, view };
  const isNew = idea === "new";
  const one = ideas?.find((one2) => one2.id === idea);
  const { messages } = talk3.conversation;
  useStore(talk3.conversation);
  const isStopped = project2?.state === "stopped";
  const missing = !ideas ? isStopped && STOPPED : !isNew && !one && !isBegunHere && texts_default.ideas.not_in_project.web;
  const isUnread = !!talk3.problem && !messages;
  const closed2 = one?.status === "closed" ? texts_default.ideas.is_closed : one?.status === "planned" && texts_default.ideas.is_planned;
  const { questions: questions2 } = talk3;
  const open9 = A2(() => new Set(questions2?.map(({ id: id2 }) => id2)), [questions2]);
  const isWorking = one?.status === "works";
  return /* @__PURE__ */ a3("div", { class: `${above3} ${comes ? coming3 : ""}`, children: /* @__PURE__ */ a3(
    Talk,
    {
      ...{ place: place9, isActive, status: status2, isOld },
      name: `idea ${id} ${idea}`,
      speaker: AGENT,
      thinks: !!project2 && startsRuns(project2),
      conversation: talk3.conversation,
      architect: heard.architect,
      open: open9,
      outbox: outboxOf(id, idea),
      bar: (bar6) => /* @__PURE__ */ a3(
        Bar,
        {
          bar: bar6,
          title: isNew ? texts_default.ideas.new_title : one?.title ?? texts_default.ideas.unnamed.web,
          canSelect: !!one,
          state: project2 ? nameOf2(project2) : status2[1],
          status: status2,
          back: { label: isFromInbox() ? texts_default.ideas.back_to_inbox_button.web : texts_default.ideas.back_to_ideas_button.web, onBack: () => goUpTo({ project: id, isIdeas: true, view }) },
          runs: isStopped || project2?.state === "paused" ? project2 : void 0,
          limits: /* @__PURE__ */ a3(
            LimitsButton,
            {
              windows: isStopped ? void 0 : heard.limits,
              place: place9,
              isOld: areLimitsOld
            }
          ),
          children: one && !isUnread && /* @__PURE__ */ a3(PartLinks, { place: place9, talk: talk3 })
        }
      ),
      missing: missing ? /* @__PURE__ */ a3("p", { class: hint4, children: missing }) : isUnread && /* @__PURE__ */ a3("p", { class: `can-select ${hint4} ${COLORS.bad}`, role: "alert", children: talk3.problem }),
      isNew: isNew || isBegunHere && !messages,
      isReady: isNew ? !!ideas : void 0,
      hint: texts_default.ideas.empty_new,
      answer: (question2) => /* @__PURE__ */ a3(
        AnswerLink,
        {
          to: { ...place9, question: { work: null, id: question2 } },
          question: questions2?.find(({ id: id2 }) => id2 === question2)
        }
      ),
      onTell,
      isReadUnknown: true,
      unknown: isNew ? texts_default.ideas.maybe_arrived.web : void 0,
      end: one?.problem && one.status === "failed" && /* @__PURE__ */ a3("div", { class: failed6, children: [
        /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: [
          "✗ The agent failed: ",
          one.problem
        ] }),
        /* @__PURE__ */ a3("p", { children: texts_default.conversation.after_failure })
      ] }),
      shortInvitation: isNew ? texts_default.text_boxes.invite_idea : texts_default.text_boxes.invite_about_idea,
      invitation: isNew ? texts_default.text_boxes.invite_idea_or_architect : texts_default.text_boxes.invite_about_idea_or_architect,
      why: (isForArchitect) => project2 ? waitingFor(project2, isForArchitect ? "architect" : { id: one?.id, isWorking }) : "",
      closed: closed2 && one ? /* @__PURE__ */ a3(Reopen, { project: id, idea: one.id, text: closed2, isCurrent: status2[0] === "good" && !isStopped }) : void 0,
      newest: isNew ? Math.max(0, ...(ideas ?? []).map(({ id: id2 }) => id2)) : void 0
    }
  ) });
}
function Reopen({ project: project2, idea, text: text15, isCurrent }) {
  const [isSending, setSending] = s2(false);
  const [problem9, setProblem] = s2();
  const open9 = async () => {
    setSending(true);
    setProblem(void 0);
    const noAnswer = texts_default.connection.no_answer_try_again.web;
    setProblem(await carryOut({ type: "reopen_idea", project: project2, idea }, noAnswer));
    setSending(false);
  };
  return /* @__PURE__ */ a3("div", { class: closed, children: [
    /* @__PURE__ */ a3("p", { children: text15 }),
    /* @__PURE__ */ a3("button", { class: key, type: "button", disabled: !isCurrent || isSending, onClick: open9, children: isSending ? texts_default.buttons.sending.web : texts_default.ideas.open_again_button }),
    problem9 && /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 })
  ] });
}

// src/conversation.ts
var MOST3 = 400;
var FEWEST = 200;
var Conversation = class extends Store {
  /** Nothing until the server has sent them. */
  messages;
  /** Those that the planner opened, in this order. */
  images = [];
  /** The planner has started a turn with all messages up to this one. */
  read = 0;
  /** What the planner does, if it works and writes nothing. */
  does = null;
  /** What it writes now. */
  writing = [];
  /** Whether it can start fresh. Nothing if it has no session. */
  session = null;
  /** When the question was asked that the architect has not answered yet. */
  architectSince = null;
  hear({ messages, seen: seen2, is_all, read: read4, does: does3, writing, session, architect_since }) {
    if (is_all || !this.messages) {
      this.messages = messages;
      this.images = [];
    } else if (messages.length > 0) {
      const all7 = new Map([...this.messages, ...messages].map((message3) => [message3.id, message3]));
      const sorted3 = [...all7.values()].sort((a4, b) => a4.id - b.id);
      this.messages = sorted3.length > MOST3 ? sorted3.slice(-FEWEST) : sorted3;
      if (sorted3.length > MOST3) {
        const oldest = this.messages[0].id;
        this.images = this.images.filter(({ after: after2 }) => after2 >= oldest);
      }
    }
    if (seen2.length > 0) this.images = [...this.images, ...seen2];
    this.read = read4;
    this.does = does3;
    this.session = session;
    this.architectSince = architect_since;
    this.writing = [...this.writing.slice(0, writing.keep), ...writing.blocks];
    this.changed();
  }
};

// src/over.ts
function isOver({ project: project2, address }, open9, seen2) {
  if (project2 === void 0) return false;
  const addresses = open9?.get(project2);
  if (!addresses) return false;
  if (address === void 0) return addresses.length === 0 || seen2.has(project2);
  return !addresses.includes(address);
}

// src/aging.ts
var PATIENCE2 = 2e3;
var Aging = class extends Store {
  isOld = false;
  /** Since it was current last. Trying again does not change it. */
  isLost = false;
  timer;
  /** `since` is when the user has arrived. It only counts while connecting. */
  tell(phase, since = Date.now()) {
    if (phase === "connecting") {
      if (this.isOld || this.timer !== void 0) return;
      this.timer = setTimeout(() => this.become(true), since + PATIENCE2 - Date.now());
      return;
    }
    if (phase !== "away") this.isLost = phase === "lost";
    this.become(this.isLost);
  }
  become(isOld) {
    clearTimeout(this.timer);
    this.timer = void 0;
    if (this.isOld === isOld) return;
    this.isOld = isOld;
    this.changed();
  }
};

// src/arrivals.ts
var Seen = class {
  counts = /* @__PURE__ */ new Map();
  /**
   * The server has said this. A number that was not known before is nothing new. After one that went
   * down, the next decision is new again. A project that is missing keeps what was seen, because it
   * comes back when the daemon does.
   */
  hear(now2) {
    for (const [project2, count7] of now2) {
      this.counts.set(project2, Math.min(this.counts.get(project2) ?? count7, count7));
    }
  }
  /** The user looks at these, which were heard before. Returns where something has arrived. */
  look(now2) {
    const more5 = [...now2].filter(([project2, count7]) => count7 > (this.counts.get(project2) ?? count7));
    for (const [project2, count7] of now2) this.counts.set(project2, count7);
    return more5.map(([project2]) => project2);
  }
};

// src/waiting.ts
var PATIENCE3 = 1e3;
var Waiting = class extends Store {
  /** Nothing until somebody has said it. */
  projects;
  counts = /* @__PURE__ */ new Map();
  /** Who says it now. Without anybody, it may be old. */
  sources = /* @__PURE__ */ new Set();
  /** What the page shows now, whether or not it is connected. */
  shown = /* @__PURE__ */ new Set();
  timers = /* @__PURE__ */ new Map();
  /** The server cannot reach what it talks about. It still says the last numbers. */
  problems = /* @__PURE__ */ new Set();
  aging = new Aging();
  /** When the user has arrived at what is shown now, or came back to it. */
  arrivedAt = 0;
  inBar = new Seen();
  inList = new Seen();
  pulses = /* @__PURE__ */ new Map();
  /** Changes when the number in the bar has to pulse. */
  pulse = 0;
  constructor() {
    super();
    document.addEventListener("visibilitychange", () => this.look());
    this.aging.listen(() => this.changed());
  }
  /** What this device has seen before, until the server says more. */
  remember(projects) {
    this.projects ??= projects;
  }
  /** The page connects to this now. */
  open(source) {
    this.shown.add(source);
    this.arrivedAt = Date.now();
    this.loseSoon(source);
    this.look();
  }
  close(source) {
    this.shown.delete(source);
    if (source === "sheet") this.end(source);
    else this.loseSoon(source);
  }
  hear({ projects }, source) {
    clearTimeout(this.timers.get(source));
    this.projects = projects;
    this.counts = new Map(projects.map(({ project: project2, needs: needs4 }) => [project2, needs4.length]));
    this.inBar.hear(this.counts);
    this.inList.hear(this.counts);
    if (!this.isCurrent) this.inBar.look(this.counts);
    this.sources.add(source);
    this.look();
  }
  /** The connection is gone. */
  lose(source) {
    this.sources.delete(source);
    if (!this.isSure) this.aging.tell("lost");
    this.end(source);
  }
  /** The page connects again, because the user came back or the network did. */
  reconnect(source) {
    this.arrivedAt = Date.now();
    this.end(source);
  }
  /** Whether the server reports a problem on this connection. */
  setProblem(source, hasProblem) {
    if (this.problems.has(source) === hasProblem) return;
    if (hasProblem) this.problems.add(source);
    else this.problems.delete(source);
    this.changed();
  }
  end(source) {
    clearTimeout(this.timers.get(source));
    this.sources.delete(source);
    this.problems.delete(source);
    this.changed();
  }
  loseSoon(source) {
    clearTimeout(this.timers.get(source));
    this.timers.set(source, setTimeout(() => this.end(source), PATIENCE3));
  }
  /** The device is not paired any more. */
  forget() {
    this.projects = void 0;
    this.counts = /* @__PURE__ */ new Map();
    this.inBar = new Seen();
    this.inList = new Seen();
    for (const source of [...this.sources]) this.end(source);
    this.aging.tell("current");
    this.changed();
  }
  /** Whether it looks old. Use this only for that, and `isCurrent` for everything else. */
  get isOld() {
    return this.aging.isOld;
  }
  /** The connection is lost, or the daemon is, and nothing newer has come since then. */
  get isLost() {
    return this.aging.isLost;
  }
  /** Somebody says it now, and reports no problem. */
  get isSure() {
    return [...this.sources].some((source) => !this.problems.has(source));
  }
  changed() {
    const phase = this.isSure ? "current" : this.problems.size > 0 ? "lost" : this.shown.size > 0 ? "connecting" : "away";
    this.aging.tell(phase, this.arrivedAt);
    super.changed();
  }
  get isCurrent() {
    return this.sources.size > 0;
  }
  /** Nothing if it may be old. A project that is not open is missing. */
  get known() {
    return this.isCurrent ? this.projects : void 0;
  }
  in(project2) {
    return this.counts.get(project2) ?? 0;
  }
  /** Changes when the number of this project in the list has to pulse. */
  pulseOf(project2) {
    return this.pulses.get(project2) ?? 0;
  }
  look() {
    if (this.isCurrent && document.visibilityState === "visible") {
      const isInList = this.shown.has("sheet");
      const arrived = this.inBar.look(this.counts);
      if (!isInList && !this.shown.has("inbox") && arrived.length > 0) this.pulse += 1;
      if (isInList) {
        for (const project2 of this.inList.look(this.counts)) this.pulses.set(project2, this.pulseOf(project2) + 1);
      }
    }
    this.changed();
  }
};
var waiting2 = new Waiting();

// src/tidy.ts
var PAUSE4 = 500;
function addressIn(route) {
  const address = route && addressOf(inInbox(route));
  return address === addressOf({}) ? void 0 : address;
}
var Tidy = class {
  /** The projects whose items the user sees in the Inbox. */
  seen = /* @__PURE__ */ new Set();
  /** When the server has last said anything. What is known is as new as that. */
  heardAt = 0;
  /** Some notifications are newer than what is known. */
  isTooEarly = false;
  timer;
  watch() {
    document.addEventListener("visibilitychange", () => this.look());
    waiting2.listen(() => this.look());
  }
  /** The user sees all that waits in these projects. */
  show(projects) {
    this.seen = new Set(projects);
    this.look();
  }
  /** The live connection has brought something, which can also be only a sign of life. */
  hear() {
    this.heardAt = Date.now();
    if (this.isTooEarly) this.look();
  }
  look() {
    clearTimeout(this.timer);
    if (!("serviceWorker" in navigator)) return;
    this.timer = setTimeout(() => {
      this.close().catch((error) => console.warn("Notifications could not be closed:", error));
    }, PAUSE4);
  }
  async close() {
    if (document.visibilityState !== "visible") return;
    const registration = await navigator.serviceWorker.getRegistration();
    const notifications2 = await registration?.getNotifications() ?? [];
    this.isTooEarly = false;
    const open9 = waiting2.known && new Map(waiting2.known.map(({ project: project2, needs: needs4 }) => [project2, needs4.map((need) => addressIn(sheetOf(project2, need)))]));
    for (const notification of notifications2) {
      const { target, at: at5 } = Object(notification.data);
      if (typeof target !== "string" || typeof at5 !== "number") continue;
      const route = routeOf(target.slice(target.indexOf("#") + 1));
      if (!isOver({ project: route.project, address: addressIn(route) }, open9, this.seen)) continue;
      if (at5 < this.heardAt) notification.close();
      else this.isTooEarly = true;
    }
  }
};
var tidy2 = new Tidy();

// src/live.ts
var SILENCE = 25e3;
var LONGEST_WAIT = 5e3;
function add2(heard, message3) {
  if (message3 === "nothing") {
    return { ...heard, last: void 0, limits: knownLimits(), areLimitsNew: false };
  }
  switch (message3.type) {
    case "questions":
      return { ...heard, questions: message3.questions };
    case "proposals":
      return { ...heard, proposals: message3.proposals };
    case "approaches":
      return { ...heard, approaches: message3.approaches };
    case "reviews":
      return { ...heard, reviews: message3.reviews };
    case "failures":
      return { ...heard, failures: message3.failures };
    case "tasks":
      return { ...heard, sections: message3.sections };
    case "board":
      return { ...heard, board: message3 };
    case "decisions":
      return { ...heard, decisions: message3 };
    case "ideas":
      return { ...heard, ideas: message3.ideas };
    case "idea_work":
      return { ...heard, ideaWork: message3.working };
    case "architect":
      return { ...heard, architect: message3 };
    case "limits":
      return { ...heard, limits: message3.windows, areLimitsNew: true };
    case "graph_mark":
      return { ...heard, mark: message3.mark };
    case "projects":
      return { ...heard, last: message3, projects: message3.projects };
    case "project": {
      const overview = message3.overview ?? heard.overview;
      return { ...heard, last: message3, project: message3.project, overview };
    }
    default:
      return { ...heard, last: message3 };
  }
}
function useLive(project2, isShown, onNotPaired, source) {
  const [connection, setConnection] = s2("connecting");
  const [heard, hear] = p2(add2, project2, (project3) => ({ ...known(project3), limits: knownLimits() }));
  const [conversation] = s2(() => new Conversation());
  d2(() => {
    setConnection("connecting");
    hear("nothing");
  }, [project2, isShown]);
  y2(() => {
    if (!isShown) return;
    const onMessage = (message3) => {
      if (message3.type === "conversation") conversation.hear(message3);
      else if (message3.type === "theme") colors.hear(project2, message3.theme);
      else if (message3.type === "waiting") {
        waiting2.hear(message3, source);
        keepWaiting(message3.projects);
      } else {
        if (message3.type === "limits") keepLimits(message3.windows);
        if (message3.type === "no_daemon" || project2 === null && problemIn(message3)) waiting2.setProblem(source, true);
        else if (message3.type === "projects" || message3.type === "project") waiting2.setProblem(source, false);
        hear(message3);
      }
    };
    waiting2.open(source);
    const stop5 = connect({ project: project2, idea: null }, onMessage, (connection2) => {
      setConnection(connection2);
      if (connection2 === "lost" || connection2 === "not_paired") waiting2.lose(source);
      if (connection2 === "connecting") waiting2.reconnect(source);
      if (connection2 === "not_paired") onNotPaired();
    });
    return () => {
      stop5();
      waiting2.close(source);
    };
  }, [project2, isShown]);
  const { last: last2 } = heard;
  y2(() => {
    if (last2?.type === "project" || last2?.type === "projects") keep(project2, heard);
  }, [heard]);
  return [connection, heard, conversation];
}
function useIdeaTalk(project2, idea, isShown) {
  const [talk3, setTalk] = s2(() => ({ conversation: new Conversation() }));
  const now2 = A2(
    () => talk3.idea === idea ? talk3 : { idea, conversation: new Conversation() },
    [talk3, idea]
  );
  y2(() => {
    if (idea === void 0 || !isShown) return;
    const { conversation } = now2;
    const change2 = (change3) => setTalk((last2) => ({ ...last2.idea === idea ? last2 : { idea, conversation }, ...change3 }));
    change2({});
    return connect({ project: project2, idea }, (message3) => {
      if (message3.type === "idea_questions") change2({ questions: message3.questions });
      else if (message3.type === "idea_decisions") change2({ decisions: message3.decisions });
      else if (message3.type === "idea_draft") change2({ drafted: message3 });
      else if (message3.type === "failed") change2({ problem: message3.message });
      else if (message3.type === "conversation") {
        conversation.hear(message3);
        change2({ problem: void 0 });
      }
    }, () => {
    });
  }, [project2, idea, isShown]);
  return now2;
}
function connect(live, onMessage, onConnection) {
  const { project: project2, idea } = live;
  let current3 = new AbortController();
  let isOver2 = false;
  let heard = 0;
  let wait = 1e3;
  let wake = () => {
  };
  let isAgain = false;
  const run = async () => {
    while (!isOver2) {
      isAgain = false;
      current3 = new AbortController();
      heard = Date.now();
      try {
        if (await open9()) {
          const response = await request("/api/live", {
            signal: current3.signal,
            body: JSON.stringify(live)
          });
          if (isOver2) return;
          onConnection("connected");
          wait = 1e3;
          await read3(response, (message3) => !isOver2 && onMessage(message3), () => {
            heard = Date.now();
            if (idea === null) tidy2.hear();
          });
          if (!isOver2) onConnection("lost");
        }
      } catch (error) {
        if (isOver2) return;
        if (error instanceof NotPaired) return end3("not_paired");
        if (!isAgain) onConnection("lost");
      }
      if (isOver2) return;
      if (isAgain) {
        onConnection("connecting");
        continue;
      }
      await new Promise((resolve) => {
        wake = resolve;
        setTimeout(resolve, wait);
      });
      wait = Math.min(wait * 2, LONGEST_WAIT);
    }
  };
  const open9 = async () => {
    if (project2 === null || idea !== null) return true;
    const answer3 = await send({ type: "open_project", project: project2 });
    if (isOver2) return false;
    onConnection("connected");
    onMessage(answer3);
    if (answer3.type === "failed") {
      const list9 = await send({ type: "list_projects" });
      if (list9.type === "projects") keep(null, list9);
    }
    return answer3.type === "project";
  };
  const again2 = () => {
    wait = 1e3;
    isAgain = true;
    current3.abort();
    wake();
  };
  const watch = () => {
    if (Date.now() - heard > SILENCE) current3.abort();
  };
  const onVisible = async () => {
    if (document.visibilityState !== "visible") return;
    if (Date.now() - heard > SILENCE / 2) return again2();
    try {
      const message3 = await send({ type: "list_projects" });
      if (!isOver2 && project2 === null) onMessage(message3);
    } catch {
      again2();
    }
  };
  const timer4 = setInterval(watch, 5e3);
  document.addEventListener("visibilitychange", onVisible);
  window.addEventListener("online", again2);
  const stop5 = () => {
    isOver2 = true;
    clearInterval(timer4);
    document.removeEventListener("visibilitychange", onVisible);
    window.removeEventListener("online", again2);
    current3.abort();
    wake();
  };
  const end3 = (connection) => {
    stop5();
    onConnection(connection);
  };
  void run();
  return stop5;
}
async function read3(response, onMessage, onHeard) {
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  let rest5 = "";
  for (; ; ) {
    const { done: done2, value } = await reader.read();
    if (done2) return;
    onHeard();
    const parts3 = (rest5 + value).split("\n\n");
    rest5 = parts3.pop() ?? "";
    for (const part6 of parts3) {
      if (part6.startsWith("data: ")) onMessage(JSON.parse(part6.slice("data: ".length)));
    }
  }
}

// src/looks-old.ts
function useLooksOld([kind3], isShown, isThere = true) {
  const [aging] = s2(() => new Aging());
  useStore(aging);
  useStore(waiting2);
  const isConnecting = kind3 === "quiet" || kind3 === "good" && !isThere;
  const phase = !isConnecting ? kind3 === "good" ? "current" : "lost" : !isShown ? "away" : waiting2.isLost ? "lost" : "connecting";
  d2(() => aging.tell(phase), [phase]);
  y2(() => () => aging.tell("away"), []);
  return aging.isOld || phase === "away" && waiting2.isLost;
}

// src/map.module.css
var old3 = "map_old";
var above4 = "map_above";
var head5 = "map_head";
var rows3 = "map_rows";
var nothing = "map_nothing";
var agent = "map_agent";
var handed = "map_handed";
var architect5 = "map_architect";
var section2 = "map_section";
var sketched = "map_sketched";
var heading4 = "map_heading";
var milestone4 = "map_milestone";
var lines4 = "map_lines";
var note3 = "map_note";
var progress = "map_progress";
var bar4 = "map_bar";
var row11 = "map_row";
var body = "map_body";
var disc3 = "map_disc";
var title10 = "map_title";
var whole3 = "map_whole";
var you7 = "map_you";
var state7 = "map_state";
var hold5 = "map_hold";
var now = "map_now";
var steps = "map_steps";
var full = "map_full";
var at4 = "map_at";
var moving = "map_moving";
var summary = "map_summary";
var small5 = "map_small";
var sketch = "map_sketch";

// src/stops.ts
var EASE2 = "cubic-bezier(0.22, 0.9, 0.24, 1)";
var mark4;
var isCalm3 = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
var BELOW_HEADING = 8;
function coveredOf(map) {
  const { scrollPaddingTop, scrollPaddingBottom } = getComputedStyle(map);
  return { above: parseFloat(scrollPaddingTop) || 0, below: parseFloat(scrollPaddingBottom) || 0 };
}
function showTask(map, task3) {
  mark4?.cancel();
  const stop5 = map.querySelector(`[data-stop="${keyOfTask(task3)}"]`);
  if (!stop5) return;
  const { top: top5, height } = stop5.getBoundingClientRect();
  const heading5 = stop5.closest("section").querySelector("[data-heading]");
  const { above: above5, below: below2 } = coveredOf(map);
  const free = map.clientHeight - above5 - below2;
  const covered = heading5.offsetHeight + BELOW_HEADING;
  map.scrollTo({
    top: map.scrollTop + top5 - map.getBoundingClientRect().top - above5 - Math.max(covered, (free - height) / 3),
    behavior: isCalm3() ? "auto" : "smooth"
  });
  const look = isCalm3() ? [{ opacity: 1 }, { opacity: 1 }] : [
    { opacity: 0, transform: "scale(0.7)" },
    { opacity: 1, transform: "none", offset: 0.15, easing: EASE2 },
    { opacity: 1, transform: "none", offset: 0.75 },
    { opacity: 0, transform: "none" }
  ];
  const disc4 = stop5.querySelector("[data-disc]") ?? stop5;
  mark4 = disc4.animate(look, { duration: 2400, pseudoElement: "::after" });
}
function uncover(part6) {
  const section3 = part6.closest("section");
  const map = section3.parentElement.parentElement;
  const heading5 = section3.querySelector("[data-heading]");
  const covered = coveredOf(map).above + heading5.offsetHeight + BELOW_HEADING;
  const hidden3 = map.getBoundingClientRect().top + covered - part6.getBoundingClientRect().top;
  if (hidden3 > 0) map.scrollTop -= hidden3;
}
var release2 = () => {
};
function holdPlace(list9) {
  release2();
  const map = list9.parentElement;
  const others2 = map.scrollHeight - list9.offsetHeight;
  let held = Infinity;
  const fit2 = () => {
    held = Math.min(held, map.scrollTop + map.clientHeight - others2);
    list9.style.minHeight = `${held}px`;
  };
  const onScroll = () => {
    fit2();
    const content6 = list9.lastElementChild.getBoundingClientRect().bottom - list9.getBoundingClientRect().top;
    if (content6 >= held) release2();
  };
  release2 = () => {
    map.removeEventListener("scroll", onScroll);
    list9.style.minHeight = "";
  };
  fit2();
  map.addEventListener("scroll", onScroll, { passive: true });
}
var keyOfTask = (task3) => `task ${task3}`;
var keyOf5 = ({ task: task3, work: work2 }) => task3 === null ? `work ${work2}` : keyOfTask(task3);
var keyOfFinished = ({ key: key2 }) => `finished ${key2}`;
function looksOf(sections) {
  const looks = /* @__PURE__ */ new Map();
  for (const section3 of sections) {
    looks.set(keyOfFinished(section3), section3.finished.length);
    for (const item4 of [...section3.open, ...section3.finished]) looks.set(keyOf5(item4), item4.icon);
  }
  return looks;
}
function useChanges(map, sections, isCurrent) {
  const seen2 = _2({ sections });
  d2(() => {
    if (!isCurrent || !sections) {
      seen2.current = { sections };
      return;
    }
    if (sections === seen2.current.sections) return;
    const { looks: before4 } = seen2.current;
    const looks = looksOf(sections);
    seen2.current = { sections, looks };
    if (!before4 || isCalm3()) return;
    for (const stop5 of map.current.querySelectorAll("[data-stop]")) {
      const key2 = stop5.dataset.stop;
      const [old4, now2] = [before4.get(key2), looks.get(key2)];
      if (old4 === void 0 || old4 === now2 || typeof old4 === "number" && old4 > Number(now2)) continue;
      stop5.querySelector("[data-disc]")?.animate([{ transform: "scale(2.1)" }, { transform: "none" }], {
        duration: 600,
        easing: EASE2
      });
    }
  }, [sections, isCurrent]);
}

// src/map.tsx
var NEW = texts_default.plan.proposed.web;
function PlanMap({ of, agents: known3, handed: handed2 = [], sections, isCurrent, isOld, onShow }) {
  const project2 = of.id;
  const agents = known3 ?? [];
  const proposals = handed2.filter(({ about: about9, tasks: tasks2 }) => about9?.type === "proposal" || about9?.type === "question" && about9.work !== null && tasks2.length === 0);
  const map = _2(null);
  useChanges(map, sections, isCurrent);
  const stops2 = new Set(sections?.flatMap(({ open: open9 }) => open9.map(({ task: task3 }) => task3)));
  const others2 = agents.filter(({ task: task3 }) => task3 === null || !stops2.has(task3));
  const link7 = (proposal) => ({ project: project2, proposal });
  return /* @__PURE__ */ a3("div", { ref: map, class: isOld ? old3 : "", children: [
    known3?.length === 0 && /* @__PURE__ */ a3("p", { class: `${above4} ${nothing}`, children: texts_default.idle.nothing_runs }),
    others2.length > 0 && /* @__PURE__ */ a3("ul", { class: above4, children: others2.map((agent2) => /* @__PURE__ */ a3("li", { class: agent, children: [
      /* @__PURE__ */ a3(Disc, { icon: agent2.icon }),
      /* @__PURE__ */ a3("p", { children: [
        /* @__PURE__ */ a3(TaskNumbers, { tasks: agent2.tasks }),
        /* @__PURE__ */ a3("b", { children: agent2.name }),
        " ",
        /* @__PURE__ */ a3("span", { class: colorOf(agent2.icon), children: [
          agent2.does,
          /* @__PURE__ */ a3(ElapsedTime, { time: agent2.time, after: afterOf(agent2) })
        ] })
      ] })
    ] }, agent2.work ?? agent2.name)) }),
    proposals.length > 0 && /* @__PURE__ */ a3("ul", { class: above4, children: proposals.map((need) => /* @__PURE__ */ a3("li", { class: handed, children: /* @__PURE__ */ a3(PageLink, { class: agent, to: sheetOf(project2, need), children: [
      /* @__PURE__ */ a3(Disc, { icon: need.icon }),
      /* @__PURE__ */ a3("p", { children: [
        /* @__PURE__ */ a3("b", { children: need.title }),
        " ",
        /* @__PURE__ */ a3("span", { class: architect5, children: [
          decidingWords(of),
          /* @__PURE__ */ a3(ElapsedTime, { time: need.since === null ? null : { type: "since", at: need.since }, after: ", " })
        ] })
      ] })
    ] }) }, `${need.about?.type} ${need.about?.id}`)) }),
    sections?.length === 0 && /* @__PURE__ */ a3("p", { class: `${above4} ${nothing}`, children: texts_default.plan.empty.web }),
    sections?.map((section3) => {
      const { key: key2, title: title12, open: open9, finished: finished3, sketches, proposal } = section3;
      const count7 = finished3.length + open9.length;
      const sketched2 = (place9) => sketches.filter(({ after: after2 }) => after2 === place9).map((sketch2) => /* @__PURE__ */ a3(SketchRow, { sketch: sketch2, to: link7(sketch2.proposal) }, `${sketch2.proposal} ${sketch2.task}`));
      return /* @__PURE__ */ a3("section", { class: `${section2} ${proposal === null ? "" : sketched}`, children: [
        proposal === null ? /* @__PURE__ */ a3("div", { class: heading4, "data-heading": true, children: /* @__PURE__ */ a3("div", { class: head5, children: [
          /* @__PURE__ */ a3("h2", { class: milestone4, children: title12 }),
          (count7 > 0 || sketches.length === 0) && /* @__PURE__ */ a3(Progress, { done: finished3.length, count: count7 })
        ] }) }) : /* @__PURE__ */ a3("h2", { class: heading4, "data-heading": true, children: /* @__PURE__ */ a3(PageLink, { class: head5, to: link7(proposal), children: [
          /* @__PURE__ */ a3("span", { class: milestone4, children: title12 }),
          " ",
          /* @__PURE__ */ a3("span", { class: note3, children: NEW })
        ] }) }),
        count7 + sketches.length > 0 && /* @__PURE__ */ a3("div", { class: rows3, children: [
          finished3.length > 0 && /* @__PURE__ */ a3(Finished, { project: project2, section: section3, onClose: () => holdPlace(map.current) }),
          /* @__PURE__ */ a3("ul", { children: [
            sketched2(null),
            open9.map((item4) => [
              /* @__PURE__ */ a3(
                Row3,
                {
                  project: project2,
                  item: item4,
                  agent: agents.find(({ work: work2, task: task3 }) => work2 !== null && work2 === item4.work && task3 !== null),
                  isCurrent,
                  canShow: (task3) => stops2.has(task3),
                  onShow
                },
                keyOf5(item4)
              ),
              ...sketched2(item4.task)
            ])
          ] })
        ] })
      ] }, key2);
    })
  ] });
}
function Progress({ done: done2, count: count7 }) {
  return /* @__PURE__ */ a3("div", { class: `${note3} ${progress}`, children: [
    done2,
    " of ",
    count7,
    " done",
    /* @__PURE__ */ a3("div", { class: bar4, "aria-hidden": "true", children: /* @__PURE__ */ a3("div", { style: { width: `${count7 > 0 ? done2 / count7 * 100 : 0}%` } }) })
  ] });
}
function RowDisc({ icon: icon2, isSmall }) {
  return /* @__PURE__ */ a3("span", { class: disc3, "data-disc": true, children: /* @__PURE__ */ a3(Disc, { icon: icon2, isSmall }) });
}
function Title({ task: task3, title: title12, project: project2 }) {
  const content6 = /* @__PURE__ */ a3("span", { class: lines4, children: [
    task3 !== null && /* @__PURE__ */ a3(TaskNumbers, { tasks: [task3] }),
    title12
  ] });
  return /* @__PURE__ */ a3("p", { class: title10, children: project2 !== void 0 && task3 !== null ? /* @__PURE__ */ a3(PageLink, { class: whole3, to: { project: project2, task: task3 }, children: content6 }) : content6 });
}
function Row3({ project: project2, item: item4, agent: agent2, isCurrent, canShow, onShow }) {
  const { icon: icon2, task: task3, title: title12, words: words2, time: time4 } = item4;
  const row13 = _2(null);
  const [look] = SIGNS[icon2];
  const isWorking = isCurrent && look === "working";
  const isMoving = useIsVisible(row13, isWorking) && isWorking;
  const isFirst2 = agent2?.task === task3;
  const needsUser = look === "you" || icon2 === "failed";
  const looks = [look === "hold" && hold5, needsUser && you7, isMoving && moving];
  const links = (tasks2) => /* @__PURE__ */ a3(TaskLinks, { ...{ tasks: tasks2, canShow, onShow } });
  return /* @__PURE__ */ a3(
    "li",
    {
      ref: row13,
      class: [row11, ...looks].filter(Boolean).join(" "),
      "data-stop": keyOf5(item4),
      children: /* @__PURE__ */ a3("div", { class: body, children: [
        /* @__PURE__ */ a3(RowDisc, { icon: icon2 }),
        /* @__PURE__ */ a3(Title, { task: task3, title: title12, project: project2 }),
        agent2 && isFirst2 ? /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3("p", { class: `${state7} ${colorOf(agent2.icon)}`, children: [
            /* @__PURE__ */ a3("span", { class: now, children: texts_default.status.now }),
            " ",
            agent2.does,
            /* @__PURE__ */ a3(ElapsedTime, { time: agent2.time, after: afterOf(agent2) })
          ] }),
          agent2.steps && /* @__PURE__ */ a3(StepBar, { steps: agent2.steps })
        ] }) : /* @__PURE__ */ a3("p", { class: `${state7} ${colorOf(icon2)}`, children: [
          words2.map((part6) => part6.type === "text" ? part6.text : links(part6.tasks)),
          agent2 && agent2.task !== null && /* @__PURE__ */ a3($, { children: [
            ", together with ",
            links([agent2.task])
          ] }),
          /* @__PURE__ */ a3(ElapsedTime, { time: time4, after: " " })
        ] })
      ] })
    }
  );
}
function StepBar({ steps: { number: number5, count: count7 } }) {
  const lookOf2 = (step2) => {
    if (step2 < number5) return full;
    return step2 === number5 ? at4 : "";
  };
  return /* @__PURE__ */ a3("div", { class: steps, "aria-hidden": "true", children: Array.from({ length: count7 }, (_3, index) => /* @__PURE__ */ a3("i", { class: lookOf2(index + 1) }, index)) });
}
function Finished({ project: project2, section: section3, onClose }) {
  const { finished: finished3 } = section3;
  const summary2 = _2(null);
  const details = _2(null);
  return /* @__PURE__ */ a3("div", { class: row11, children: /* @__PURE__ */ a3("details", { ref: details, onToggle: () => uncover(summary2.current), children: [
    /* @__PURE__ */ a3(
      "summary",
      {
        ref: summary2,
        class: `${body} ${summary}`,
        "data-stop": keyOfFinished(section3),
        onClick: () => details.current.open && onClose(),
        children: [
          /* @__PURE__ */ a3(RowDisc, { icon: "done" }),
          finished3.length,
          " finished"
        ]
      }
    ),
    /* @__PURE__ */ a3("ul", { children: finished3.map((item4) => /* @__PURE__ */ a3("li", { class: `${row11} ${body} ${small5}`, children: [
      /* @__PURE__ */ a3(RowDisc, { icon: item4.icon, isSmall: true }),
      /* @__PURE__ */ a3(Title, { task: item4.task, title: item4.title, project: project2 }),
      /* @__PURE__ */ a3(ElapsedTime, { time: item4.time })
    ] }, keyOf5(item4))) })
  ] }) });
}
function SketchRow({ sketch: sketch2, to }) {
  return /* @__PURE__ */ a3("li", { class: `${row11} ${sketch}`, children: /* @__PURE__ */ a3(PageLink, { class: body, to, children: [
    /* @__PURE__ */ a3(RowDisc, { icon: "added" }),
    /* @__PURE__ */ a3(Title, { task: sketch2.task, title: sketch2.title }),
    /* @__PURE__ */ a3("p", { class: `${state7} ${COLORS.warning}`, children: NEW })
  ] }) });
}
function useIsVisible(element, isWanted) {
  const [isVisible2, setVisible] = s2(false);
  y2(() => {
    if (!isWanted) return;
    const observer = new IntersectionObserver((entries) => setVisible(entries.at(-1).isIntersecting));
    observer.observe(element.current);
    return () => {
      observer.disconnect();
      setVisible(false);
    };
  }, [isWanted]);
  return isVisible2;
}

// src/project.module.css
var page7 = "project_page";
var list7 = "project_list";
var tasks = "project_tasks";
var behind2 = "project_behind";
var stopped = "project_stopped";

// src/plan.module.css
var cause = "plan_cause";
var kind = "plan_kind";
var added2 = "plan_added";
var changed3 = "plan_changed";
var removed2 = "plan_removed";
var line8 = "plan_line";
var text11 = "plan_text";

// src/plan.tsx
var WORDS3 = {
  stopped: texts_default.proposal.stopped.web,
  over: texts_default.notices.proposal_decided.web
};
function PlanSheet(props) {
  const { project: project2, id, proposals, isCurrent } = props;
  const place9 = { project: project2.id, proposal: id };
  const [comment3, setComment] = s2(() => readDraft(place9) ?? "");
  const [isRejecting, setRejecting] = s2(false);
  const open9 = proposals?.find((one) => one.id === id);
  const last2 = _2(void 0);
  if (open9) last2.current = open9;
  const proposal = last2.current;
  const decision2 = useDecision(props, !!open9, WORDS3);
  const { isSending, isStaying, isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4 } = decision2;
  const architect7 = useArchitect({
    project: project2,
    state: proposal?.architect,
    what: { type: "proposal", id, revision: proposal?.revision ?? 0 },
    about: { type: "proposal", id },
    isThere: props.hasArchitect,
    decision: decision2
  });
  const shown = proposal && contentOf3(proposal);
  const [read4, setRead] = s2(shown);
  y2(() => {
    if (read4 === void 0) setRead(shown);
  }, [shown]);
  const hasChanged = read4 !== void 0 && read4 !== shown;
  const top5 = _2(null);
  if (!proposal) {
    return /* @__PURE__ */ a3(Sheet, { frame: props.frame, icon: "plan", name: texts_default.proposal.title.web, actions: /* @__PURE__ */ a3("p", { role: "status", children: notice5 }), children: [
      isOver2 && /* @__PURE__ */ a3(UnsentComment, { text: comment3 }),
      !notice5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.proposal.not_here.web })
    ] });
  }
  const write3 = (text15) => {
    setComment(text15);
    if (text15) keepDraft(place9, text15);
    else removeDraft(place9);
  };
  const forget2 = () => removeDraft(place9);
  const accept = () => send4({ type: "proposal", id }, "Accepted", {
    type: "accept_proposal",
    project: project2.id,
    proposal: id,
    revision: proposal.revision
  }, forget2);
  const reject2 = () => send4({ type: "proposal", id }, "Rejected", {
    type: "reject_proposal",
    project: project2.id,
    proposal: id,
    comment: comment3.trim()
  }, forget2);
  const readAgain = () => {
    setRead(shown);
    top5.current?.scrollIntoView();
  };
  const fits = proposal.problem === null;
  const why2 = !isCurrent ? texts_default.deciding.not_connected.web : notice5 || (!fits ? texts_default.deciding.only_reject : hasChanged ? texts_default.proposal.plan_changed.web : "");
  const buttons2 = architect7.question || (isRejecting ? /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(
      CommentBox,
      {
        label: texts_default.text_boxes.title_rejection.web,
        value: comment3,
        isFixed: isSending,
        onChange: write3
      },
      "comment"
    ),
    /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        disabled: isSending,
        onClick: () => setRejecting(false),
        children: texts_default.buttons.back.web
      },
      "back"
    ),
    /* @__PURE__ */ a3("button", { class: bad2, type: "button", disabled: !canSend, onClick: reject2, children: isSending && !isStaying ? texts_default.buttons.sending.web : texts_default.buttons.reject }, "no")
  ] }) : /* @__PURE__ */ a3($, { children: [
    architect7.line,
    hasChanged && fits ? /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: readAgain, children: texts_default.buttons.read_again.web }, "again") : /* @__PURE__ */ a3(
      "button",
      {
        class: bad2,
        type: "button",
        disabled: !canSend,
        onClick: () => setRejecting(true),
        children: texts_default.buttons.reject
      },
      "reject"
    ),
    /* @__PURE__ */ a3(
      "button",
      {
        class: go,
        type: "button",
        disabled: !canSend || !fits || hasChanged,
        onClick: accept,
        children: isSending && !isStaying ? texts_default.buttons.sending.web : texts_default.buttons.accept
      },
      "accept"
    )
  ] }));
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    /* @__PURE__ */ a3("p", { class: hasChanged ? COLORS.warning : COLORS.quiet, role: "status", children: why2 }, "why"),
    isOver2 ? /* @__PURE__ */ a3(UnsentComment, { text: comment3 }, "unsent") : buttons2,
    isOver2 && /* @__PURE__ */ a3(WhereDecided, { state: proposal.architect, chat: props.chat }, "decided")
  ] });
  return /* @__PURE__ */ a3(Sheet, { frame: props.frame, icon: "plan", name: texts_default.proposal.title.web, actions: actions2, children: [
    /* @__PURE__ */ a3("h1", { ref: top5, class: title2, children: [
      proposal.who,
      " a change"
    ] }),
    /* @__PURE__ */ a3(Markdown, { blocks: proposal.reason }),
    proposal.causes.map((cause2) => /* @__PURE__ */ a3("p", { class: `can-select ${cause} ${COLORS.quiet}`, children: cause2 }, cause2)),
    /* @__PURE__ */ a3(Outcome, { state: proposal.architect }),
    fits ? /* @__PURE__ */ a3(Changes, { changes: proposal.changes }) : /* @__PURE__ */ a3(Problem, { children: [
      "It does not fit the plan any more: ",
      proposal.problem
    ] })
  ] });
}
var contentOf3 = ({ reason, causes, problem: problem9, changes: changes2 }) => JSON.stringify([reason, causes, problem9, changes2]);
var KINDS = {
  added: [texts_default.proposal.added.web, added2],
  changed: [texts_default.proposal.changed.web, changed3],
  removed: [texts_default.proposal.removed.web, removed2]
};
function Changes({ changes: changes2 }) {
  const counts2 = Object.keys(KINDS).flatMap((kind3) => {
    const count7 = changes2.filter((change2) => change2.kind === kind3).length;
    return count7 > 0 ? [`${count7} ${kind3}`] : [];
  });
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: counts2.join(", ") || texts_default.proposal.no_changes.web }),
    /* @__PURE__ */ a3("ul", { children: changes2.map((change2, index) => (
      // With its name, so that an open text closes if something else takes its place.
      /* @__PURE__ */ a3(ChangeCard, { change: change2 }, `${index} ${change2.task} ${change2.title}`)
    )) })
  ] });
}
function ChangeCard({ change: { kind: kind3, task: task3, title: title12, details } }) {
  const [word3, color] = KINDS[kind3];
  return /* @__PURE__ */ a3("li", { class: box4, children: [
    /* @__PURE__ */ a3("p", { class: `${kind} ${color}`, children: [
      /* @__PURE__ */ a3(Disc, { icon: kind3 }),
      word3
    ] }),
    /* @__PURE__ */ a3("h3", { class: item, children: [
      /* @__PURE__ */ a3(TaskNumbers, { tasks: task3 === null ? [] : [task3] }),
      title12
    ] }),
    details.map((detail, index) => /* @__PURE__ */ a3(Detail, { kind: kind3, detail }, index)),
    kind3 === "changed" && details.length === 0 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.proposal.only_removed })
  ] });
}
function Detail({ kind: kind3, detail }) {
  if (detail.type === "line") return /* @__PURE__ */ a3("p", { class: `can-select ${line8}`, children: detail.text });
  const { name: name8, text: text15, old: old4 } = detail;
  const isNew = kind3 === "changed" && old4.length === 0;
  const title12 = name8 ?? texts_default.task.description;
  return /* @__PURE__ */ a3("div", { class: text11, children: [
    name8 === null ? /* @__PURE__ */ a3(Markdown, { blocks: text15 }) : /* @__PURE__ */ a3(Fold, { title: old4.length > 0 ? `${title12}, changed` : isNew ? `${title12}, new` : title12, blocks: text15 }),
    old4.length > 0 && /* @__PURE__ */ a3(Fold, { title: `${title12} until now`, blocks: old4 })
  ] });
}

// src/planner.tsx
var PLANNER = { name: texts_default.conversation.planner, who: "the planner" };
function PlannerPage({ id, project: project2, isActive, conversation, questions: questions2, architect: architect7, status: status2, isOld }) {
  useStore(conversation);
  const { session } = conversation;
  const place9 = { project: id, isPlanner: true };
  const isCurrent = status2[0] === "good";
  const isStopped = project2?.state === "stopped";
  const canStartFresh = !!project2 && !isStopped && project2.state !== "paused" && session?.type === "goes_on";
  d2(() => {
    setPlannerButton(canStartFresh ? {
      label: texts_default.start_fresh.title.web,
      Icon: FreshIcon,
      onPress: () => goTo({ ...place9, fresh: true }),
      isDisabled: !isCurrent
    } : void 0);
    return () => setPlannerButton(void 0);
  }, [canStartFresh, isCurrent]);
  const open9 = A2(
    () => new Set(questions2?.filter(({ work: work2 }) => work2 === null).map(({ id: id2 }) => id2)),
    [questions2]
  );
  return /* @__PURE__ */ a3(
    Talk,
    {
      ...{ place: place9, isActive, status: status2, isOld, conversation, open: open9, architect: architect7 },
      name: `${id}`,
      speaker: PLANNER,
      thinks: !!project2 && startsRuns(project2),
      outbox: outboxOf(id),
      bar: (bar6) => /* @__PURE__ */ a3(BarRow, { bar: bar6 }),
      missing: isStopped && /* @__PURE__ */ a3("p", { class: hint4, children: texts_default.conversation.stopped.web }),
      hint: texts_default.conversation.empty.web,
      answer: (question2) => /* @__PURE__ */ a3(
        AnswerLink,
        {
          to: { ...place9, question: { work: null, id: question2 } },
          question: questions2?.find(({ work: work2, id: id2 }) => work2 === null && id2 === question2)
        }
      ),
      end: session?.type === "waits" && /* @__PURE__ */ a3("p", { class: waits4, role: "status", children: [
        "○ ",
        session.words
      ] }),
      shortInvitation: texts_default.text_boxes.invite_planner,
      invitation: texts_default.text_boxes.invite_planner_or_architect,
      why: (isForArchitect) => project2 ? waitingFor(project2, isForArchitect ? "architect" : void 0) : "",
      closed: project2 ? void 0 : /* @__PURE__ */ a3($, {})
    }
  );
}

// src/question.tsx
var WORDS4 = {
  stopped: texts_default.question_pane.stopped.web,
  over: texts_default.notices.question_over.web
};
function QuestionSheet(props) {
  const { frame: frame2, project: project2, place: place9, questions: questions2, isCurrent, idea, onAnswer } = props;
  const route = { project: project2.id, ...idea !== void 0 && { isIdeas: true, idea }, question: place9 };
  const [kept] = s2(() => readDraft(route));
  const [drafts, setDrafts] = s2(kept?.parts);
  const [isDismissing, setDismissing] = s2(false);
  const open9 = questions2?.find((one) => one.id === place9.id && one.work === place9.work);
  const last2 = _2(kept?.question);
  if (open9) last2.current = open9;
  const question2 = last2.current;
  const decision2 = useDecision(props, !!open9, WORDS4);
  const { isSending, isStaying, isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4 } = decision2;
  const about9 = idea === void 0 ? { type: "question", ...place9 } : { type: "idea", id: idea, has_draft: false };
  const architect7 = useArchitect({
    project: project2,
    state: question2?.architect,
    what: idea === void 0 ? { type: "question", ...place9 } : { type: "idea_question", idea, id: place9.id },
    about: about9,
    isThere: props.hasArchitect,
    decision: decision2
  });
  const icon2 = place9.work === null ? "planner" : "answer";
  if (!question2) {
    return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: icon2, name: texts_default.question_pane.title.web, actions: /* @__PURE__ */ a3("p", { role: "status", children: notice5 }), children: !notice5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.question_pane.not_here.web }) });
  }
  const parts3 = drafts ?? question2.parts.map(() => EMPTY);
  const change2 = (index, draft) => {
    const changed4 = parts3.map((one, at5) => at5 === index ? draft : one);
    setDrafts(changed4);
    keepDraft(route, { question: question2, parts: changed4 });
  };
  const forget2 = () => removeDraft(route);
  const answers = question2.parts.map((part6, index) => answerOf(parts3[index] ?? EMPTY, part6, index + 1));
  const given = answers.filter((answer4) => answer4 !== void 0);
  const missing = missingIn(question2.parts, answers.map((answer4) => answer4 !== void 0));
  const why2 = isCurrent ? notice5 || missing : texts_default.connection.cannot_send.web;
  const isSeveral = question2.parts.length > 1;
  const asked = { project: project2.id, question: place9.id };
  const answer3 = () => {
    onAnswer?.();
    void send4(
      about9,
      "Sent",
      idea === void 0 ? { type: "answer_question", ...asked, work: place9.work, answers: given } : { type: "answer_idea", ...asked, idea, answers: given },
      forget2
    );
  };
  const dismiss = () => {
    setDismissing(false);
    const request2 = idea === void 0 ? { type: "dismiss_question", ...asked } : { type: "dismiss_idea_question", ...asked, idea };
    void send4(about9, "Dismissed", request2, forget2);
  };
  const buttons2 = architect7.question || (isDismissing ? /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { role: "alert", children: idea === void 0 ? texts_default.questions.dismiss : texts_default.questions.dismiss_in_idea }, "ask"),
    /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: () => setDismissing(false), children: texts_default.questions.no_keep }, "no"),
    /* @__PURE__ */ a3("button", { class: bad2, type: "button", disabled: !canSend, onClick: dismiss, children: texts_default.questions.yes_dismiss }, "yes")
  ] }) : /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: COLORS.quiet, role: "status", children: why2 }, "why"),
    architect7.line,
    place9.work === null && /* @__PURE__ */ a3(
      "button",
      {
        class: key,
        type: "button",
        disabled: !canSend,
        onClick: () => setDismissing(true),
        children: texts_default.buttons.dismiss
      },
      "dismiss"
    ),
    /* @__PURE__ */ a3(
      "button",
      {
        class: go,
        type: "button",
        disabled: !canSend || missing !== "",
        onClick: answer3,
        children: isSending && !isStaying ? texts_default.buttons.sending.web : texts_default.answering.send_button
      },
      "send"
    )
  ] }));
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    isOver2 ? /* @__PURE__ */ a3("p", { role: "status", children: notice5 }, "over") : buttons2,
    isOver2 && /* @__PURE__ */ a3(WhereDecided, { state: question2.architect, chat: props.chat }, "decided")
  ] });
  return /* @__PURE__ */ a3(Sheet, { frame: frame2, icon: icon2, name: texts_default.question_pane.title.web, actions: actions2, children: [
    /* @__PURE__ */ a3("h1", { class: title2, children: /* @__PURE__ */ a3(WorkTitle, { title: question2.from, tasks: question2.tasks }) }),
    isSeveral && /* @__PURE__ */ a3(Outcome, { state: question2.architect }),
    question2.parts.map((part6, index) => /* @__PURE__ */ a3(
      Part,
      {
        part: part6,
        title: isSeveral ? `Question ${index + 1} of ${question2.parts.length}` : "",
        draft: parts3[index] ?? EMPTY,
        isFixed: isOver2 || isSending,
        above: !isSeveral && /* @__PURE__ */ a3(Outcome, { state: question2.architect }),
        onChange: (draft) => change2(index, draft)
      },
      index
    ))
  ] });
}

// src/reading.ts
var PATIENCE4 = 3e4;
var NO_ANSWER5 = texts_default2.connection.no_answer.web;
function useReading(project2, work2, open9) {
  const [reading, setReading] = s2({ state: "reading", problem: "" });
  const [attempt, setAttempt] = s2(0);
  const { advice: advice3, ...rest5 } = open9 ?? {};
  const known3 = reading.newest?.changes.commit;
  const isBehind = !!known3 && !!advice3?.some(({ commit }) => commit !== known3);
  y2(() => {
    if (isBehind) setAttempt((last2) => last2 + 1);
  }, [isBehind]);
  y2(() => {
    setReading((last2) => ({ ...last2, state: "reading", problem: "" }));
    if (!open9) return;
    const leaving4 = new AbortController();
    const { signal } = leaving4;
    const read4 = async () => {
      const answer3 = await send({ type: "read_review", project: project2, work: work2 }, { patience: PATIENCE4, signal });
      if (answer3.type === "review") {
        return { state: "read", newest: { about: open9, changes: answer3 }, problem: "" };
      }
      return { state: "failed", problem: problemIn(answer3)?.[1] ?? NO_ANSWER5 };
    };
    void read4().catch(() => ({ state: "failed", problem: NO_ANSWER5 })).then((now2) => !signal.aborted && setReading((last2) => ({ ...last2, ...now2 })));
    return () => leaving4.abort();
  }, [!!open9, JSON.stringify(rest5), attempt]);
  return [reading, () => setAttempt((last2) => last2 + 1)];
}
function useSince(project2, work2, version2, isReadable) {
  const commit = version2?.was_reviewed ? version2.commit : void 0;
  const [last2, setLast] = s2();
  const [attempt, setAttempt] = s2(0);
  const known3 = last2?.commit === commit ? last2?.since : void 0;
  const isKnown = known3?.state === "read" || known3?.state === "none";
  y2(() => {
    if (!commit || !isReadable || isKnown) return;
    setLast(void 0);
    const leaving4 = new AbortController();
    const { signal } = leaving4;
    const read4 = async () => {
      const answer3 = await send({ type: "read_since", project: project2, work: work2, commit }, { patience: PATIENCE4, signal });
      if (answer3.type !== "since") return { state: "failed", problem: problemIn(answer3)?.[1] ?? NO_ANSWER5 };
      const { changes: changes2 } = answer3;
      return changes2 ? { state: "read", changes: changes2, problem: "" } : { state: "none", problem: "" };
    };
    void read4().catch(() => ({ state: "failed", problem: NO_ANSWER5 })).then((since2) => !signal.aborted && setLast({ commit, since: since2 }));
    return () => leaving4.abort();
  }, [commit, isReadable, attempt]);
  const since = commit ? known3 ?? { state: "reading", problem: "" } : { state: "none", problem: "" };
  return [since, () => setAttempt((last3) => last3 + 1)];
}

// src/review.module.css
var why = "review_why";
var result2 = "review_result";
var check = "review_check";
var failed7 = "review_failed";
var output2 = "review_output";
var more4 = "review_more";
var reject = "review_reject";
var send3 = "review_send";

// src/reviewed.module.css
var reviewed = "reviewed_reviewed";
var note4 = "reviewed_note";

// src/reviewed.tsx
function Reviewed({ advice: advice3, sentBack, commit, isOver: isOver2, onSeen }) {
  const all7 = _2(null);
  const top5 = _2(null);
  useStill(all7, JSON.stringify([advice3, sentBack, isOver2]), commit);
  y2(() => {
    const element = top5.current;
    const observer = new IntersectionObserver(
      (entries) => onSeen(entries.at(-1).isIntersecting),
      { root: scrollerOf(element) }
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return /* @__PURE__ */ a3("div", { ref: all7, class: reviewed, children: [
    /* @__PURE__ */ a3("div", { ref: top5, class: reviewed, children: /* @__PURE__ */ a3(AboutWhole, { all: advice3, isOver: isOver2 }) }),
    /* @__PURE__ */ a3(SentBackBefore, { all: sentBack })
  ] });
}
function useStill(ref, content6, commit) {
  const last2 = _2({ content: content6, commit });
  const end3 = () => ref.current.getBoundingClientRect().bottom;
  const isSame3 = last2.current.commit === void 0 || last2.current.commit === commit;
  const before4 = ref.current && isSame3 && last2.current.content !== content6 ? end3() : void 0;
  d2(() => {
    last2.current = { content: content6, commit };
    if (before4 === void 0) return;
    const moved = end3() - before4;
    const scroller3 = scrollerOf(ref.current);
    if (scroller3 && Math.abs(moved) >= 1) scroller3.scrollTop += moved;
  }, [content6, commit]);
}
function AdviceNote({ count: count7, onShow }) {
  return /* @__PURE__ */ a3("p", { children: /* @__PURE__ */ a3("button", { class: note4, type: "button", onClick: onShow, children: [
    "☆ ",
    count7 === 1 ? "recommendation" : `${count7} recommendations`,
    " at the top"
  ] }) });
}

// src/since.module.css
var choice2 = "since_choice";
var button5 = "since_button";
var size = "since_size";
var text12 = "since_text";
var failed8 = "since_failed";

// src/since.tsx
var ALL = texts_default.review.all_changes.web;
var NEW2 = texts_default.review.new_changes.web;
var countOf2 = (files4) => `${files4} ${files4 === 1 ? "file" : "files"}`;
function sizeOf3({ state: state9, changes: changes2 }) {
  if (state9 === "failed") return "not read";
  if (!changes2) return "reading...";
  return changes2.files.length === 0 ? "nothing" : countOf2(changes2.files.length);
}
function Choice({ isNew, files: files4, since, onChoose }) {
  const button8 = (name8, size2, isButtonNew) => /* @__PURE__ */ a3(
    "button",
    {
      class: button5,
      type: "button",
      "aria-pressed": isNew === isButtonNew,
      onClick: () => onChoose(isButtonNew),
      children: [
        name8,
        " ",
        /* @__PURE__ */ a3("span", { class: size, children: size2 })
      ]
    }
  );
  return /* @__PURE__ */ a3("div", { class: choice2, role: "group", "aria-label": texts_default.review.which_changes.web, children: [
    button8(ALL, countOf2(files4), false),
    button8(NEW2, sizeOf3(since), true)
  ] });
}
function NewPart({ since, onRetry, children }) {
  const { state: state9, changes: changes2, problem: problem9 } = since;
  if (state9 === "failed") {
    return /* @__PURE__ */ a3("div", { class: failed8, children: [
      /* @__PURE__ */ a3("p", { class: COLORS.bad, role: "status", children: [
        "The new changes could not be loaded. ",
        problem9
      ] }),
      /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: onRetry, children: texts_default.buttons.try_again })
    ] });
  }
  if (!changes2) return /* @__PURE__ */ a3("p", { class: `${text12} ${COLORS.quiet}`, role: "status", children: texts_default.review.reading_new_changes.web });
  if (changes2.files.length === 0) {
    return /* @__PURE__ */ a3("p", { class: text12, role: "status", children: texts_default.review.no_new_changes.web });
  }
  const { conflicts: conflicts2 } = changes2;
  return /* @__PURE__ */ a3($, { children: [
    conflicts2.length > 0 && /* @__PURE__ */ a3("p", { class: `can-select ${text12} ${COLORS.warning}`, children: [
      listed(conflicts2),
      " ",
      conflicts2.length === 1 ? "also shows" : "also show",
      " how the work was fitted to merged work, with the conflict markers of Git."
    ] }),
    children
  ] });
}
var NAMES2 = 3;
function listed(names4) {
  const shown = names4.slice(0, names4.length > NAMES2 ? NAMES2 - 1 : NAMES2);
  const more5 = names4.length - shown.length;
  const all7 = more5 > 0 ? [...shown, `${more5} more files`] : shown;
  return all7.length === 1 ? all7[0] : `${all7.slice(0, -1).join(", ")} and ${all7.at(-1)}`;
}

// src/review.tsx
var NONE3 = [];
function ReviewSheet(props) {
  const { project: project2, work: work2, reviews, sections, isCurrent } = props;
  const route = { project: project2.id, review: work2 };
  const [draft, setDraft] = s2(() => readDraft(route));
  const [chosen3, setStep] = s2("look");
  const [writing, setWriting] = s2();
  const [left5] = useKeptState(`left ${work2}`, () => ({}));
  const step2 = writing ? "place" : chosen3;
  const open9 = reviews?.find((one) => one.work === work2);
  const last2 = _2(void 0);
  if (open9) last2.current = open9;
  const now2 = wordsOf(work2, sections);
  const decision2 = useDecision(props, !!open9, {
    stopped: texts_default.deciding.stopped_work.web,
    over: `This work does not wait for your review any more.${now2 ? ` Its state now: ${now2}.` : ""}`
  });
  const { isSending, isOver: isOver2, canSend, notice: notice5, problem: problem9, send: send4 } = decision2;
  const isReadable = isCurrent && project2.state !== "stopped";
  const [reading, readAgain] = useReading(project2.id, work2, isReadable ? open9 : void 0);
  y2(() => void (problem9 && readAgain()), [problem9]);
  const [shown, setShown] = s2();
  const { newest: newest3 } = reading;
  const isSame3 = shown && newest3?.changes.commit === shown.changes.commit;
  const version2 = isSame3 || !shown ? newest3 : shown;
  y2(() => setShown(version2), [version2]);
  const isNewer = !isOver2 && version2 !== void 0 && newest3 !== version2;
  const about9 = version2?.about ?? last2.current;
  const changes2 = version2?.changes;
  const advice3 = (last2.current?.advice ?? []).filter(({ commit }) => !changes2 || commit === changes2.commit).map(({ advice: advice4 }) => advice4);
  const [seesAdvice, setSeesAdvice] = s2(true);
  const top5 = _2(null);
  const { comment: comment3 = "", reason = "", placed: placed2 = NONE3 } = draft ?? {};
  const marked = writing && keyOf2(writing);
  useInView(top5, marked);
  const onComment = _2(() => {
  });
  const [since, readSinceAgain] = useSince(project2.id, work2, changes2, isReadable && !!open9);
  const { changes: fresh } = since;
  const [wantsNew, setWantsNew] = useKeptState(`new ${work2}`, () => false);
  const isNew = wantsNew && since.state !== "none";
  const [hasSeenNew, setSeenNew] = s2(wantsNew);
  const choose = (isNew2) => {
    setWantsNew(isNew2);
    if (isNew2) setSeenNew(true);
  };
  const views = A2(() => {
    if (!changes2) return void 0;
    const { commit } = changes2;
    const all8 = { commit, isNew: false, files: changes2.files };
    const now3 = fresh && { commit, isNew: true, files: fresh.files };
    return { all: all8, now: now3 };
  }, [changes2, fresh]);
  const inAll = A2(() => views && spread(placed2, views.all, views.now), [placed2, views]);
  const inNew = A2(() => views?.now && spread(placed2, views.now, views.all), [placed2, views]);
  const [view, other2] = isNew ? [views?.now, views?.all] : [views?.all, views?.now];
  const shownAt = writing && view && writing.commit === view.commit ? placeIn2(view, other2, writing) : void 0;
  const markedHere = shownAt && keyOf2(shownAt);
  const markedInAll = isNew ? void 0 : markedHere;
  const files4 = A2(
    () => changes2 && inAll && /* @__PURE__ */ a3(
      Files,
      {
        commit: changes2.commit,
        isNew: false,
        total: changes2.total,
        files: changes2.files,
        comments: inAll.shown,
        marked: markedInAll,
        onComment: (place9) => onComment.current(place9)
      },
      changes2.commit
    ),
    [changes2, inAll, markedInAll]
  );
  const unseen = (isNew ? inNew?.hidden : inAll?.hidden) ?? placed2.filter((one) => one.commit === changes2?.commit);
  const markedInNew = isNew ? markedHere : void 0;
  const newFiles = A2(
    () => changes2 && fresh && inNew && hasSeenNew && /* @__PURE__ */ a3(
      Files,
      {
        commit: changes2.commit,
        isNew: true,
        total: fresh.total,
        files: fresh.files,
        comments: inNew.shown,
        marked: markedInNew,
        onComment: (place9) => onComment.current(place9)
      },
      changes2.commit
    ),
    [changes2, fresh, inNew, markedInNew, hasSeenNew]
  );
  const all7 = writing ? put(placed2, writing) : placed2;
  const unsentTexts = [
    comment3.trim(),
    ...sorted(all7).map((one) => `${nameOf3(one)}
${one.text}`),
    reason.trim()
  ].filter(Boolean);
  const unsent3 = /* @__PURE__ */ a3(UnsentComment, { text: unsentTexts.join("\n\n"), count: unsentTexts.length }, "unsent");
  if (!about9) {
    return /* @__PURE__ */ a3(
      Sheet,
      {
        frame: props.frame,
        icon: "review",
        name: texts_default.review.title.web,
        actions: /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3("p", { role: "status", children: notice5 }),
          isOver2 && unsent3
        ] }),
        children: [
          draft && /* @__PURE__ */ a3("h1", { class: title2, children: /* @__PURE__ */ a3(WorkTitle, { title: draft.from, tasks: draft.tasks }) }),
          !notice5 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.review.not_here.web })
        ]
      }
    );
  }
  const keep2 = (next3) => {
    if (next3.comment || next3.reason || next3.placed?.length) keepDraft(route, next3);
    else removeDraft(route);
  };
  const write3 = (changed4) => {
    const next3 = { from: about9.from, tasks: about9.tasks, commit: draft?.commit, comment: comment3, reason, placed: placed2, ...changed4 };
    setDraft(next3);
    keep2(next3);
    return next3;
  };
  const writePlaced = (next3) => {
    setWriting(next3);
    const { from, tasks: tasks2 } = about9;
    keep2({ from, tasks: tasks2, commit: draft?.commit, comment: comment3, reason, placed: put(placed2, next3) });
  };
  const close4 = (comments2) => {
    setWriting(void 0);
    setStep("look");
    write3({ placed: comments2 });
  };
  const add3 = (written) => {
    delete left5[keyOf2(written)];
    close4(put(placed2, written));
  };
  const leave = (written) => {
    const isChanged = written.text !== (find(placed2, written)?.text ?? "");
    if (isChanged) left5[keyOf2(written)] = written.text;
    close4(placed2);
  };
  onComment.current = (tapped) => {
    const comments2 = writing ? put(placed2, writing) : placed2;
    const place9 = (view && spread(comments2, view, other2).originals.get(keyOf2(tapped))) ?? tapped;
    if (isOver2 || isSending || marked === keyOf2(place9)) return;
    if (writing) write3({ placed: comments2 });
    const { commit, isNew: isNew2, file: file3, line: line9, name: name8, number: number5, isRemoved } = place9;
    const text15 = left5[keyOf2(place9)] ?? find(comments2, place9)?.text ?? "";
    setWriting({ commit, isNew: isNew2, file: file3, line: line9, name: name8, number: number5, isRemoved, text: text15 });
  };
  const what2 = { type: "review", id: work2 };
  const forget2 = () => removeDraft(route);
  const target = { project: project2.id, work: work2 };
  const approve = () => changes2 && send4(what2, "Approved", { type: "approve_work", ...target, commit: changes2.commit }, forget2);
  const request2 = changes2 && {
    type: "request_changes",
    ...target,
    commit: changes2.commit,
    comment: comment3.trim(),
    ...requested(placed2, changes2.commit)
  };
  const requestChanges = () => request2 && send4(what2, "Sent", request2, forget2);
  const reject2 = () => send4(what2, "Rejected", { type: "reject_work", ...target, reason: reason.trim() }, forget2);
  const showNewest = () => {
    setShown(newest3);
    setStep("look");
    top5.current?.scrollIntoView();
  };
  const showTop = () => {
    top5.current?.scrollIntoView();
    top5.current?.parentElement?.focus({ preventScroll: true });
  };
  const failed9 = changes2?.checks.filter((check2) => !check2.passed).length ?? 0;
  const failure = failed9 === 1 ? "A check failed." : `${failed9} checks failed.`;
  const hasGeneral = comment3.trim() !== "";
  const comments = placed2.length + Number(hasGeneral);
  const hasComment = comments > 0;
  const tooLong = step2 === "comment" && request2 ? tooLongBy(request2) : 0;
  const canDecide = canSend && !!changes2 && !isNewer && reading.state !== "reading";
  const isWriting2 = step2 === "comment" || step2 === "reject" || step2 === "place";
  const isOlder = hasGeneral && !!draft?.commit && !!changes2 && draft.commit !== changes2.commit;
  const [kind3, why2] = (() => {
    if (!isCurrent) return ["quiet", texts_default.deciding.not_connected.web];
    if (notice5) return ["quiet", notice5];
    if (isNewer) {
      return ["warning", `There is a new version of this work.${isWriting2 ? " Go back to read it." : ""}`];
    }
    if (step2 === "sure") return ["bad", `${failure} Approve this work anyway?`];
    if (step2 === "comment") {
      if (tooLong > 0) {
        return ["bad", `Your comments are too long to be sent together, by about ${tooLong.toLocaleString("en")} characters. Make them shorter.`];
      }
      const older2 = isOlder ? texts_default.review.older_comment.web : "";
      if (placed2.length === 0) return ["warning", older2];
      const others2 = `Your ${count2(placed2.length)} on lines and files ${placed2.length === 1 ? "is" : "are"} sent, too.`;
      return [isOlder ? "warning" : "quiet", `${older2} ${others2}`.trim()];
    }
    if (step2 === "place" || step2 === "reject") return ["quiet", ""];
    if (!changes2) {
      return reading.state === "failed" ? ["bad", `The changes could not be loaded. ${reading.problem} ${texts_default.deciding.changes_not_seen}`] : ["quiet", `${texts_default.deciding.changes_being_read} ${texts_default.deciding.changes_not_seen}`];
    }
    if (hasComment) {
      return ["warning", comments === 1 ? texts_default.review.unsent_comment.web : `You have ${comments} unsent comments. Send them, or remove them to approve.`];
    }
    const whole5 = isNew ? texts_default.review.approve_all.web : "";
    return failed9 > 0 ? ["bad", `${failure} ${whole5}`.trim()] : ["quiet", whole5];
  })();
  const back2 = /* @__PURE__ */ a3("button", { class: key, type: "button", disabled: isSending, onClick: () => setStep("look"), children: texts_default.buttons.back.web }, "back");
  const buttons2 = () => {
    switch (step2) {
      case "comment":
        return /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3(
            CommentBox,
            {
              label: `What has to change? ${placed2.length > 0 ? "You can leave it empty." : "The worker then goes on with this work."}`,
              value: comment3,
              isFixed: isSending,
              onChange: (comment4) => write3({ comment: comment4, commit: changes2?.commit })
            },
            "comment"
          ),
          back2,
          /* @__PURE__ */ a3(
            "button",
            {
              class: `${go} ${send3}`,
              type: "button",
              disabled: !canDecide || !hasComment || tooLong > 0,
              onClick: requestChanges,
              children: isSending ? texts_default.buttons.sending.web : texts_default.buttons.send.web
            },
            "send"
          )
        ] });
      case "place": {
        const written = writing;
        const isNew2 = !find(placed2, written);
        const place9 = nameOf3(written).slice(written.name.lastIndexOf("/") + 1);
        const isEarlier = written.commit !== changes2?.commit;
        return /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3(
            CommentBox,
            {
              label: `Your comment on ${place9}${isEarlier ? " in the previous version" : ""}`,
              value: written.text,
              isFixed: false,
              onChange: (text15) => writePlaced({ ...written, text: text15 })
            },
            `place ${marked}`
          ),
          /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: () => leave(written), children: texts_default.buttons.back.web }, "leave"),
          !isNew2 && /* @__PURE__ */ a3("button", { class: bad2, type: "button", onClick: () => add3({ ...written, text: "" }), children: texts_default.buttons.remove.web }, "remove"),
          /* @__PURE__ */ a3("button", { class: go, type: "button", onClick: () => add3(written), children: isNew2 ? texts_default.review.add_comment_button.web : texts_default.review.change_comment_button.web }, "add")
        ] });
      }
      case "reject":
        return /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3(
            CommentBox,
            {
              label: `Why do you reject this work? ${onHold(about9.tasks.length)}You can leave the reason empty.`,
              value: reason,
              isFixed: isSending,
              onChange: (reason2) => write3({ reason: reason2 })
            },
            "reason"
          ),
          back2,
          /* @__PURE__ */ a3("button", { class: bad2, type: "button", disabled: !canSend || isNewer, onClick: reject2, children: isSending ? texts_default.buttons.sending.web : texts_default.buttons.reject }, "no")
        ] });
      case "sure":
        return /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3(
            "button",
            {
              class: bad2,
              type: "button",
              disabled: !canDecide || hasComment,
              onClick: approve,
              children: isSending ? texts_default.buttons.sending.web : texts_default.buttons.approve_anyway
            },
            "anyway"
          ),
          back2
        ] });
      case "look":
        return /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3(
            "button",
            {
              class: `${bad2} ${reject}`,
              type: "button",
              disabled: !canSend || isNewer,
              onClick: () => setStep("reject"),
              children: texts_default.buttons.reject
            },
            "reject"
          ),
          isNewer ? /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: showNewest, children: texts_default.review.read_new_version_button.web }, "newer") : !changes2 && reading.state === "failed" ? /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: readAgain, children: texts_default.buttons.try_again }, "again") : /* @__PURE__ */ a3(
            "button",
            {
              class: failed9 > 0 || hasComment ? go : key,
              type: "button",
              disabled: !canDecide,
              onClick: () => setStep("comment"),
              children: texts_default.buttons.request_changes
            },
            "request"
          ),
          /* @__PURE__ */ a3(
            "button",
            {
              class: failed9 > 0 ? key : go,
              type: "button",
              disabled: !canDecide || hasComment,
              onClick: failed9 > 0 ? () => setStep("sure") : approve,
              children: isSending ? texts_default.buttons.sending.web : failed9 > 0 ? texts_default.buttons.approve_anyway : texts_default.buttons.approve
            },
            "approve"
          )
        ] });
    }
  };
  const actions2 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, role: "alert", children: problem9 }, "problem"),
    advice3.length > 0 && !seesAdvice && !isOver2 && !isWriting2 && /* @__PURE__ */ a3(AdviceNote, { count: advice3.length, onShow: showTop }, "advice"),
    /* @__PURE__ */ a3("p", { class: COLORS[kind3], role: "status", children: why2 }, "why"),
    isOver2 ? unsent3 : buttons2()
  ] });
  return /* @__PURE__ */ a3(Sheet, { frame: props.frame, icon: "review", name: texts_default.review.title.web, actions: actions2, children: [
    /* @__PURE__ */ a3("h1", { ref: top5, class: title2, children: /* @__PURE__ */ a3(WorkTitle, { title: about9.from, tasks: about9.tasks }) }),
    /* @__PURE__ */ a3(
      Reviewed,
      {
        advice: advice3,
        sentBack: about9.sent_back,
        commit: changes2?.commit,
        isOver: isOver2,
        onSeen: setSeesAdvice
      }
    ),
    /* @__PURE__ */ a3(Summary, { about: about9 }),
    changes2 && /* @__PURE__ */ a3(Checks, { checks: changes2.checks }),
    changes2 && /* @__PURE__ */ a3(Images, { above: route, files: changes2.images }),
    changes2 && since.state !== "none" && /* @__PURE__ */ a3(Choice, { isNew, files: changes2.files.length, since, onChoose: choose }),
    /* @__PURE__ */ a3(
      OtherComments,
      {
        title: texts_default.review.comments_on_last_version.web,
        about: texts_default.review.comments_are_sent.web,
        where: " in the previous version",
        comments: changes2 ? placed2.filter((one) => one.commit !== changes2.commit) : NONE3,
        marked,
        onOpen: (place9) => onComment.current(place9)
      }
    ),
    /* @__PURE__ */ a3(
      OtherComments,
      {
        title: `Comments in "${isNew ? ALL : NEW2}"`,
        about: texts_default.review.comments_not_shown.web,
        comments: unseen,
        marked,
        onOpen: (place9) => onComment.current(place9)
      }
    ),
    /* @__PURE__ */ a3("div", { role: "group", "aria-label": texts_default.review.changes.web, "aria-disabled": isOver2, hidden: isNew, children: files4 }),
    hasSeenNew && /* @__PURE__ */ a3("div", { role: "group", "aria-label": NEW2, "aria-disabled": isOver2, hidden: !isNew, children: /* @__PURE__ */ a3(NewPart, { since, onRetry: readSinceAgain, children: newFiles }) }),
    !changes2 && !isOver2 && reading.state === "reading" && /* @__PURE__ */ a3("p", { class: `${part} ${COLORS.quiet}`, children: texts_default.details.reading_changes.web })
  ] });
}
function useInView(inside2, marked) {
  y2(() => {
    const content6 = inside2.current?.parentElement;
    const element = content6?.querySelector("[data-marked]");
    if (!marked || !content6 || !element) return;
    let wasShown = true;
    const watcher = new ResizeObserver(() => {
      const isShown = content6.offsetHeight > 0;
      if (isShown && wasShown) element.scrollIntoView({ block: "nearest" });
      wasShown = isShown;
    });
    watcher.observe(content6);
    return () => {
      watcher.disconnect();
      if (document.activeElement?.matches("textarea")) return;
      const target = element.querySelector("[data-at]") ?? element;
      if (target.isConnected) target.focus({ preventScroll: true });
    };
  }, [marked]);
}
function onHold(tasks2) {
  if (tasks2 === 0) return "";
  return tasks2 === 1 ? "Its task is put on hold until you release it in the TUI. " : "Its tasks are put on hold until you release them in the TUI. ";
}
function Summary({ about: { why: why2, decision: decision2, summary: summary2, suggestions, results: results2, told } }) {
  return /* @__PURE__ */ a3($, { children: [
    why2 && (why2.weight === "note" ? /* @__PURE__ */ a3("p", { class: `can-select ${why} ${COLORS.quiet}`, children: why2.text }) : /* @__PURE__ */ a3("div", { class: why, children: /* @__PURE__ */ a3(Problem, { isWarning: why2.weight === "warning", children: why2.text }) })),
    /* @__PURE__ */ a3(Text, { name: texts_default.details.decision_of_worker, blocks: decision2 }),
    decision2.length > 0 ? /* @__PURE__ */ a3(Text, { name: texts_default.details.summary.web, blocks: summary2 }) : /* @__PURE__ */ a3(Markdown, { blocks: summary2 }),
    /* @__PURE__ */ a3(Suggestions, { of: suggestions }),
    results2.length > 0 && /* @__PURE__ */ a3("section", { class: part, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: texts_default.review.tasks.web }),
      /* @__PURE__ */ a3("ul", { children: results2.map(({ task: task3, title: title12, icon: icon2, words: words2, reason }) => /* @__PURE__ */ a3("li", { class: `${box4} ${result2}`, children: [
        /* @__PURE__ */ a3(Disc, { icon: icon2 }),
        /* @__PURE__ */ a3("div", { children: [
          /* @__PURE__ */ a3("h3", { class: item, children: [
            /* @__PURE__ */ a3(TaskNumber, { task: task3 }),
            " ",
            title12
          ] }),
          /* @__PURE__ */ a3("p", { class: "can-select", children: reason ? `${words2}: ${reason}` : words2 })
        ] })
      ] }, task3)) })
    ] }),
    told.length > 0 && /* @__PURE__ */ a3("section", { class: part, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: texts_default.review.messages_to_worker.web }),
      told.map(({ who: who2, text: text15 }, index) => /* @__PURE__ */ a3(Fold, { title: who2, blocks: text15 }, index))
    ] })
  ] });
}
function Checks({ checks: checks3 }) {
  if (checks3.length === 0) return null;
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h2", { class: section, children: texts_default.review.checks.web }),
    checks3.map(({ command, passed, output: output4 }, index) => {
      const color = passed ? COLORS.good : COLORS.bad;
      const name8 = /* @__PURE__ */ a3($, { children: [
        passed ? /* @__PURE__ */ a3(TickIcon, {}) : /* @__PURE__ */ a3(CrossIcon, {}),
        " ",
        passed ? "passed" : "failed",
        ": ",
        /* @__PURE__ */ a3("code", { children: command })
      ] });
      if (passed || !output4.trim()) {
        return /* @__PURE__ */ a3("p", { class: `${check} ${passed ? "" : failed7} ${color}`, children: name8 }, index);
      }
      return /* @__PURE__ */ a3("details", { class: `${fold} ${check} ${failed7} ${color}`, children: [
        /* @__PURE__ */ a3("summary", { children: /* @__PURE__ */ a3("span", { children: name8 }) }),
        /* @__PURE__ */ a3("div", { class: text6, children: /* @__PURE__ */ a3("div", { class: output2, children: output4 }) })
      ] }, index);
    })
  ] });
}
function Images({ above: above5, files: files4 }) {
  const [showsAll, setShowsAll] = useKeptState(`images ${above5.review}`, () => false);
  const [fitting, setFitting] = s2(1);
  const row13 = _2(null);
  const isEmpty2 = files4.length === 0;
  d2(() => {
    const element = row13.current;
    if (!element) return;
    const measure = () => {
      const list9 = element.querySelector("ul");
      const width = list9.querySelector("li").offsetWidth;
      if (width === 0) return;
      const gap2 = parseFloat(getComputedStyle(list9).columnGap);
      setFitting(Math.max(1, Math.floor((list9.clientWidth + gap2) / (width + gap2))));
    };
    measure();
    const watcher = new ResizeObserver(measure);
    watcher.observe(element);
    return () => watcher.disconnect();
  }, [isEmpty2]);
  if (isEmpty2) return null;
  const shown = showsAll ? files4 : files4.slice(0, fitting);
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("div", { class: row2, children: [
      /* @__PURE__ */ a3("h2", { class: section, children: texts_default.output.images }),
      files4.length > fitting && /* @__PURE__ */ a3("button", { class: more4, type: "button", onClick: () => setShowsAll(!showsAll), children: showsAll ? texts_default.review.fewer_images_button.web : `Show all ${files4.length}` })
    ] }),
    /* @__PURE__ */ a3("div", { ref: row13, children: /* @__PURE__ */ a3(SeenPictures, { above: above5, images: shown.map((file3) => ({ key: file3, file: file3 })), all: files4, by: "the agents" }) })
  ] });
}

// src/seen-draft.ts
function useSeenDraft(project2, idea, drafted) {
  const [kept, setKept] = s2();
  const seen2 = A2(() => {
    if (idea === void 0 || !drafted) return void 0;
    return seenAfter(kept?.idea === idea ? kept.seen : knownDraft(project2, idea), drafted);
  }, [project2, idea, drafted, kept]);
  const keep2 = (next3) => {
    if (idea === void 0) return;
    keepSeenDraft(project2, idea, next3);
    setKept({ idea, seen: next3 });
  };
  y2(() => {
    if (seen2 && (kept?.idea !== idea || kept?.seen !== seen2)) keep2(seen2);
  }, [seen2]);
  const compareFromNow = F2(() => drafted && keep2(seenNow(drafted)), [project2, idea, drafted]);
  return [seen2, compareFromNow];
}

// src/chart.ts
function nearest(x3, width, count7) {
  return Math.min(count7 - 1, Math.max(0, Math.floor(x3 / width * count7)));
}
function columnAfter(key2, chosen3, count7) {
  const last2 = count7 - 1;
  switch (key2) {
    case "ArrowLeft":
      return Math.max(0, (chosen3 ?? count7) - 1);
    case "ArrowRight":
      return Math.min(last2, (chosen3 ?? -1) + 1);
    case "Home":
      return 0;
    case "End":
      return last2;
    default:
      return void 0;
  }
}
var GAP2 = 10;
var MOST4 = 7;
var STEPS = [1, 2, 3, 4, 6, 12];
function labelsOf(widths, width, isFromStart) {
  const count7 = widths.length;
  const slot = width / count7;
  const place9 = (index) => {
    const own4 = widths[index];
    const middle4 = (index + 0.5) * slot;
    return { index, left: Math.max(0, Math.min(width - own4, middle4 - own4 / 2)) };
  };
  for (const step2 of STEPS) {
    const start2 = isFromStart ? 0 : (count7 - 1) % step2;
    const labels2 = [];
    for (let index = start2; index < count7; index += step2) labels2.push(place9(index));
    const fits = labels2.every(({ left: left5 }, at5) => {
      const before4 = labels2[at5 - 1];
      return !before4 || before4.left + widths[before4.index] + GAP2 <= left5;
    });
    if (fits && labels2.length <= MOST4) return labels2;
  }
  return count7 > 0 ? [place9(isFromStart ? 0 : count7 - 1)] : [];
}

// src/usage.module.css
var graphs2 = "usage_graphs";
var problem6 = "usage_problem";
var switches = "usage_switches";
var option2 = "usage_option";
var none = "usage_none";
var sum = "usage_sum";
var mark5 = "usage_mark";
var about8 = "usage_about";
var newContext = "usage_newContext";
var output3 = "usage_output";
var cost = "usage_cost";
var work = "usage_work";
var conflicts = "usage_conflicts";
var checks = "usage_checks";
var changes = "usage_changes";
var planning = "usage_planning";
var architect6 = "usage_architect";
var review = "usage_review";
var other = "usage_other";
var chart2 = "usage_chart";
var axis = "usage_axis";
var plot = "usage_plot";
var column3 = "usage_column";
var some = "usage_some";
var chosen2 = "usage_chosen";
var unknown = "usage_unknown";
var labels = "usage_labels";
var current2 = "usage_current";
var exact = "usage_exact";
var note5 = "usage_note";
var whole4 = "usage_whole";
var kinds2 = "usage_kinds";
var most = "usage_most";
var row12 = "usage_row";
var title11 = "usage_title";
var count5 = "usage_count";
var amount = "usage_amount";
var go2 = "usage_go";
var bar5 = "usage_bar";
var rows4 = "usage_rows";

// src/usage.tsx
var known2 = /* @__PURE__ */ new Map();
function useSpent({ id, usage, runs, planning: planning2 }, canRead) {
  const [spent, setSpent] = s2(() => known2.get(id));
  const [problem9, setProblem] = s2();
  const newest3 = _2(() => {
  });
  y2(() => {
    if (!canRead) return;
    let isReading = false;
    let isOld = false;
    let leave = () => {
    };
    const read4 = () => {
      if (isReading) {
        isOld = true;
        return;
      }
      isReading = true;
      isOld = false;
      const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
      leave = ask({ type: "read_usage", project: id, zone }, (answer3) => {
        isReading = false;
        if (answer3?.type === "usage") {
          known2.set(id, answer3.spent);
          setSpent(answer3.spent);
          setProblem(void 0);
        } else {
          setProblem((answer3 && problemIn(answer3)?.[1]) ?? texts_default.connection.no_answer.web);
        }
        if (isOld) read4();
      });
    };
    const onVisible = () => document.visibilityState === "visible" && read4();
    newest3.current = read4;
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      newest3.current = () => {
      };
      document.removeEventListener("visibilitychange", onVisible);
      leave();
    };
  }, [id, canRead]);
  y2(() => newest3.current(), [id, canRead, JSON.stringify(usage), runs, planning2]);
  return [spent, problem9, () => newest3.current()];
}
var PERIODS = [["today", texts_default.usage.today_tab], ["week", texts_default.usage.week_tab], ["all", texts_default.usage.all_tab]];
function Graphs({ project: project2, place: place9, isCurrent, isOld, sections }) {
  const [spent, problem9, readAgain] = useSpent(project2, isCurrent);
  const [choices, setChoices] = useKeptState(
    `usage ${project2.id}`,
    () => ({ period: "week", inDollars: false, isMilestones: false }),
    true
  );
  const choose = (some2) => setChoices((last2) => ({ ...last2, ...some2 }));
  const { period, inDollars, isMilestones, column: column4 } = choices;
  const shown = spent?.[period];
  const measured = inDollars ? shown?.dollars : shown?.tokens;
  return /* @__PURE__ */ a3("section", { class: graphs2, children: [
    /* @__PURE__ */ a3("h2", { class: title2, children: [
      "Used in ",
      nameOf2(project2)
    ] }),
    problem9 && isCurrent && /* @__PURE__ */ a3("div", { class: problem6, children: [
      /* @__PURE__ */ a3(Problem, { role: "alert", children: [
        spent ? texts_default.usage.older_numbers.web : texts_default.usage.not_read.web,
        " ",
        problem9
      ] }),
      /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: readAgain, children: texts_default.buttons.try_again })
    ] }),
    spent?.is_empty ? /* @__PURE__ */ a3("p", { children: texts_default.usage.empty }) : (spent || !problem9) && /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("div", { class: switches, children: [
        /* @__PURE__ */ a3(
          Switch,
          {
            label: texts_default.usage.period.web,
            options: PERIODS,
            chosen: period,
            onChoose: (period2) => choose({ period: period2, column: void 0 })
          }
        ),
        /* @__PURE__ */ a3(
          Switch,
          {
            label: texts_default.usage.unit.web,
            options: [[false, texts_default.usage.tokens_button], [true, texts_default.usage.dollars_button]],
            chosen: inDollars,
            onChoose: (inDollars2) => choose({ inDollars: inDollars2 })
          }
        )
      ] }),
      !spent || !shown || !measured ? /* @__PURE__ */ a3(GraphsShape, {}) : !shown.runs ? /* @__PURE__ */ a3("p", { class: none, children: texts_default.usage.empty_period }) : /* @__PURE__ */ a3("div", { class: isOld ? old : "", children: [
        /* @__PURE__ */ a3(Sum, { measured, runs: shown.runs }),
        /* @__PURE__ */ a3("p", { class: about8, children: inDollars ? spent.prices : texts_default.usage.about_graphs.web }),
        /* @__PURE__ */ a3(
          Chart,
          {
            measured,
            isHours: period === "today",
            chosen: column4,
            onChoose: (column5) => choose({ column: column5 })
          }
        ),
        measured.notes.map((note6) => /* @__PURE__ */ a3("p", { class: note5, children: note6 }, note6)),
        /* @__PURE__ */ a3(Kinds, { measured }),
        /* @__PURE__ */ a3("div", { class: `${part} ${row2} ${most}`, children: [
          /* @__PURE__ */ a3("h3", { class: section, children: texts_default.usage.most.web }),
          /* @__PURE__ */ a3(
            Switch,
            {
              label: texts_default.usage.rows.web,
              options: [[false, texts_default.usage.tasks_tab], [true, texts_default.usage.milestones_tab]],
              chosen: isMilestones,
              onChoose: (isMilestones2) => choose({ isMilestones: isMilestones2 })
            }
          )
        ] }),
        /* @__PURE__ */ a3(
          List,
          {
            rows: isMilestones ? measured.milestones : measured.tasks,
            place: place9,
            sections
          }
        )
      ] })
    ] })
  ] });
}
function Switch({ label: label3, options: options2, chosen: chosen3, onChoose }) {
  return /* @__PURE__ */ a3("div", { class: switch2, role: "group", "aria-label": label3, children: options2.map(([value, name8]) => /* @__PURE__ */ a3(
    "button",
    {
      class: `${link5} ${option2}`,
      type: "button",
      "aria-pressed": value === chosen3,
      onClick: () => onChoose(value),
      children: name8
    },
    name8
  )) });
}
var TOKENS = [newContext, output3];
var DOLLARS = [cost];
var colorsOf = (parts3) => parts3.length === 1 ? DOLLARS : TOKENS;
var KINDS2 = {
  work,
  conflicts,
  failed_checks: checks,
  requested_changes: changes,
  planning,
  architect: architect6,
  reviews: review,
  other
};
function Sum({ measured: { amounts, columns: columns3 }, runs }) {
  const colors2 = colorsOf(columns3[0]?.parts ?? []);
  const [count7, ...what2] = runs.split(" ");
  return /* @__PURE__ */ a3("ul", { class: sum, children: [
    amounts.map(({ amount: amount2, name: name8 }, index) => /* @__PURE__ */ a3("li", { children: [
      /* @__PURE__ */ a3("b", { children: amount2 }),
      /* @__PURE__ */ a3("span", { children: [
        colors2[index] && /* @__PURE__ */ a3("i", { class: `${mark5} ${colors2[index]}` }),
        name8
      ] })
    ] }, name8)),
    /* @__PURE__ */ a3("li", { children: [
      /* @__PURE__ */ a3("b", { children: count7 }),
      /* @__PURE__ */ a3("span", { children: what2.join(" ") })
    ] }, "runs")
  ] });
}
var percent = (size2, all7) => `${all7 > 0 ? size2 / all7 * 100 : 0}%`;
function Chart({ measured: { columns: columns3, top: top5, marks }, isHours, chosen: chosen3, onChoose }) {
  const plot2 = _2(null);
  const found2 = columns3.findIndex(({ name: name8 }) => name8 === chosen3);
  const index = found2 < 0 ? void 0 : found2;
  const column4 = columns3[found2];
  const choose = (index2) => onChoose(columns3[index2]?.name);
  const columnAt = (x3) => {
    const { left: left5, width } = plot2.current.getBoundingClientRect();
    return nearest(x3 - left5, width, columns3.length);
  };
  const newest3 = _2({ choose, columnAt });
  newest3.current = { choose, columnAt };
  const hasSlid = _2(false);
  d2(() => {
    let from = 0;
    const slide2 = (way) => newest3.current.choose(newest3.current.columnAt(from + way));
    const over = () => void setTimeout(() => hasSlid.current = false);
    return follow(plot2.current, {
      axis: "x",
      isOurs: (_3, way, __, { clientX }) => {
        from = clientX + way;
        return true;
      },
      onBegin: () => {
        hasSlid.current = true;
        plot2.current.focus({ preventScroll: true });
      },
      onMove: slide2,
      onEnd: over,
      onCancel: over
    });
  }, []);
  const onKeyDown = (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const next3 = columnAfter(event.key, index, columns3.length);
    if (next3 === void 0) return;
    event.preventDefault();
    choose(next3);
  };
  const [first5, last2] = [columns3[0], columns3.at(-1)];
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h3", { class: section, children: texts_default.usage.over_time }),
    /* @__PURE__ */ a3("div", { class: chart2, children: [
      /* @__PURE__ */ a3("div", { class: axis, "aria-hidden": "true", children: marks.map((mark6, at5) => /* @__PURE__ */ a3("span", { children: mark6 }, at5)) }),
      /* @__PURE__ */ a3(
        "div",
        {
          ref: plot2,
          class: plot,
          role: "slider",
          tabIndex: 0,
          "aria-label": `Over time, ${columns3.length} columns from ${first5?.name} to ${last2?.name}`,
          "aria-valuemin": 0,
          "aria-valuemax": columns3.length,
          "aria-valuenow": found2 + 1,
          "aria-valuetext": column4 ? `${column4.name}: ${column4.numbers}` : texts_default.usage.no_column.web,
          onKeyDown,
          onClick: ({ clientX }) => {
            if (hasSlid.current) return;
            const next3 = columnAt(clientX);
            onChoose(next3 === index ? void 0 : columns3[next3]?.name);
          },
          children: columns3.map((one, at5) => /* @__PURE__ */ a3(Column, { column: one, top: top5, isChosen: at5 === index }, at5))
        }
      ),
      /* @__PURE__ */ a3(Labels, { columns: columns3, isHours, chosen: index })
    ] }),
    /* @__PURE__ */ a3("p", { class: exact, children: column4 ? /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3("b", { children: column4.name }),
      /* @__PURE__ */ a3("br", {}),
      column4.numbers.replaceAll("≥ ", "≥ ")
    ] }) : texts_default.usage.choose_column.web })
  ] });
}
function Column({ column: { parts: parts3, is_unknown }, top: top5, isChosen }) {
  const colors2 = colorsOf(parts3);
  return /* @__PURE__ */ a3("div", { class: `${column3} ${isChosen ? chosen2 : ""}`, children: [
    is_unknown && /* @__PURE__ */ a3("span", { class: unknown, children: "?" }),
    parts3.map((size2, at5) => /* @__PURE__ */ a3("div", { class: `${colors2[at5]} ${size2 > 0 ? some : ""}`, style: { height: percent(size2, top5) } }, at5))
  ] });
}
function Labels({ columns: columns3, isHours, chosen: chosen3 }) {
  const line9 = _2(null);
  const [labels2, setLabels] = s2([]);
  const names4 = columns3.map(({ label: label3 }) => label3);
  d2(() => {
    const element = line9.current;
    const measure = () => {
      const pen = document.createElement("canvas").getContext("2d");
      pen.font = getComputedStyle(element).font;
      const widths = names4.map((name8) => Math.ceil(pen.measureText(name8).width));
      setLabels(labelsOf(widths, element.clientWidth, isHours));
    };
    const watcher = new ResizeObserver(measure);
    watcher.observe(element);
    measure();
    return () => watcher.disconnect();
  }, [names4.join()]);
  return /* @__PURE__ */ a3("div", { ref: line9, class: labels, "aria-hidden": "true", children: labels2.map(({ index, left: left5 }) => /* @__PURE__ */ a3("span", { class: index === chosen3 ? current2 : "", style: { left: `${left5}px` }, children: names4[index] }, index)) });
}
function Kinds({ measured: { kinds: kinds3 } }) {
  const all7 = kinds3.reduce((sum2, { size: size2 }) => sum2 + size2, 0);
  return /* @__PURE__ */ a3("section", { class: part, children: [
    /* @__PURE__ */ a3("h3", { class: section, children: texts_default.usage.by_kind }),
    /* @__PURE__ */ a3("div", { class: whole4, "aria-hidden": "true", children: kinds3.map(({ kind: kind3, name: name8, size: size2 }) => /* @__PURE__ */ a3("div", { class: `${KINDS2[kind3]} ${size2 > 0 ? some : ""}`, style: { width: percent(size2, all7) } }, name8)) }),
    /* @__PURE__ */ a3("ul", { class: kinds2, children: kinds3.map(({ kind: kind3, name: name8, share }) => /* @__PURE__ */ a3("li", { children: [
      /* @__PURE__ */ a3("i", { class: `${mark5} ${KINDS2[kind3]}` }),
      name8,
      " ",
      /* @__PURE__ */ a3("b", { children: share })
    ] }, name8)) })
  ] });
}
function List({ rows: rows5, place: place9, sections }) {
  const there = new Set(sections?.flatMap(({ open: open9, finished: finished3 }) => [...open9, ...finished3]).map(({ task: task3 }) => task3));
  const largest2 = Math.max(...rows5.map(({ parts: parts3 }) => sizeOf4(parts3)));
  return /* @__PURE__ */ a3("ul", { class: rows4, children: rows5.map((row13) => /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(Row4, { ...{ row: row13, place: place9, largest: largest2 }, canShow: (task3) => there.has(task3) }) }, row13.tasks.join() || row13.title)) });
}
var sizeOf4 = (parts3) => (parts3 ?? []).reduce((sum2, size2) => sum2 + size2, 0);
function Row4({ row: { tasks: tasks2, title: title12, count: count7, amount: amount2, parts: parts3 }, place: place9, largest: largest2, canShow }) {
  const [task3] = tasks2;
  const to = tasks2.length === 1 && task3 !== void 0 && canShow(task3) ? { ...place9, task: task3 } : void 0;
  const text15 = (numbers) => /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("span", { class: title11, children: [
      numbers,
      title12,
      count7 && /* @__PURE__ */ a3("span", { class: count5, children: [
        " ",
        count7
      ] })
    ] }),
    /* @__PURE__ */ a3("b", { class: amount, children: amount2 }),
    /* @__PURE__ */ a3("span", { class: go2, "aria-hidden": "true", children: to && "›" }),
    parts3 && /* @__PURE__ */ a3("span", { class: bar5, "aria-hidden": "true", children: parts3.map((size2, at5) => /* @__PURE__ */ a3(
      "i",
      {
        class: `${colorsOf(parts3)[at5]} ${size2 > 0 ? some : ""}`,
        style: { width: percent(size2, largest2) }
      },
      at5
    )) })
  ] });
  if (to) return /* @__PURE__ */ a3(PageLink, { class: row12, to, children: text15(/* @__PURE__ */ a3(TaskNumbers, { tasks: tasks2 })) });
  const show = (task4) => goTo({ ...place9, task: task4 });
  return /* @__PURE__ */ a3("div", { class: row12, children: text15(
    tasks2.length > 1 ? /* @__PURE__ */ a3($, { children: [
      /* @__PURE__ */ a3(TaskLinks, { tasks: tasks2, canShow, onShow: show }),
      " "
    ] }) : /* @__PURE__ */ a3(TaskNumbers, { tasks: tasks2 })
  ) });
}

// src/above.module.css
var place8 = "above_place";
var leaving2 = "above_leaving";
var page8 = "above_page";

// src/above.tsx
function Above({ isOpen: isOpen2, name: name8, onLeave, onGone, onKey, children }) {
  const dialog = _2(null);
  const page11 = _2(null);
  const movement = _2(void 0);
  d2(() => {
    const element = dialog.current;
    if (isOpen2 && !element.open) element.showModal();
    if (!isOpen2) element.close();
    movement.current ??= new Movement(
      [[page11.current, (at5) => ({ opacity: `${1 - at5}`, transform: at5 === 0 ? "none" : `scale(${1 - at5 * 0.04})` })]],
      isOpen2 && mayMove() ? 1 : 0
    );
    if (!isOpen2 && !mayMove()) return onGone();
    void movement.current.to(isOpen2 ? 0 : 1).then((hasArrived) => hasArrived && !isOpen2 && onGone());
  }, [isOpen2]);
  return /* @__PURE__ */ a3(
    "dialog",
    {
      ref: dialog,
      class: `${place8} ${isOpen2 ? "" : leaving2}`,
      "aria-label": name8,
      inert: !isOpen2,
      onKeyDown: onKey,
      onCancel: (event) => {
        event.preventDefault();
        onLeave();
      },
      onClose: (event) => !event.currentTarget.open && onLeave(),
      children: /* @__PURE__ */ a3("div", { ref: page11, class: page8, children })
    }
  );
}

// src/saved-name.ts
var ENDINGS = /* @__PURE__ */ new Map([
  ["image/png", ["png"]],
  ["image/jpeg", ["jpg", "jpeg"]],
  ["image/gif", ["gif"]],
  ["image/webp", ["webp"]],
  ["image/svg+xml", ["svg"]]
]);
function savedName(name8 = "image", type2) {
  const endings = ENDINGS.get(type2);
  const lower3 = name8.toLowerCase();
  if (!endings || endings.some((ending) => lower3.endsWith(`.${ending}`))) return name8;
  return `${name8}.${endings[0]}`;
}

// src/viewer.module.css
var page9 = "viewer_page";
var surface2 = "viewer_surface";
var track = "viewer_track";
var slide = "viewer_slide";
var slideBefore = "viewer_slideBefore";
var slideAfter = "viewer_slideAfter";
var image4 = "viewer_image";
var text13 = "viewer_text";
var count6 = "viewer_count";
var button6 = "viewer_button";
var close3 = "viewer_close";
var download = "viewer_download";
var before3 = "viewer_before";
var after = "viewer_after";

// src/viewer.tsx
var inConversation = ({ messages }, image5) => messages?.flatMap(({ images: images4 }) => images4).find(({ id }) => id === image5);
function ImageViewer({ frame: frame2, route, project: project2, image: image5, conversation, isCurrent }) {
  useStore(conversation);
  return /* @__PURE__ */ a3(
    Viewer,
    {
      frame: frame2,
      images: useImagesWith(route, String(image5)),
      image: String(image5),
      name: inConversation(conversation, image5)?.name,
      onShow: (next3) => goOver({ ...route, image: Number(next3) }),
      draw: (one, slide2) => /* @__PURE__ */ a3(SentSlide, { ...{ slide: slide2, project: project2, conversation, isCurrent }, image: Number(one) })
    }
  );
}
function SentSlide({ slide: slide2, project: project2, image: image5, conversation, isCurrent }) {
  const found2 = inConversation(conversation, image5);
  const [wasThere, setThere] = s2(false);
  y2(() => {
    if (isCurrent && found2) setThere(true);
  }, [isCurrent, !!found2]);
  const { url, type: type2, hasFailed, onRetry, onBroken } = usePicture(sentImage(project2, image5), wasThere);
  const missing = conversation.messages && !found2 && isCurrent ? texts_default.images.not_in_conversation.web : void 0;
  return /* @__PURE__ */ a3(Slide, { ...{ ...slide2, url, type: type2, hasFailed, missing, onRetry, onBroken }, name: found2?.name });
}
function FileViewer({ frame: frame2, project: project2, path: path3, isCurrent }) {
  return /* @__PURE__ */ a3(
    Viewer,
    {
      frame: frame2,
      images: [path3],
      image: path3,
      name: nameIn(path3),
      onShow: () => {
      },
      draw: (path4, slide2) => /* @__PURE__ */ a3(FileSlide, { ...{ slide: slide2, project: project2, path: path4, isCurrent } })
    }
  );
}
function FileSlide({ slide: slide2, project: project2, path: path3, isCurrent }) {
  const [wasThere, setThere] = s2(false);
  y2(() => {
    if (isCurrent) setThere(true);
  }, [isCurrent]);
  const shown = usePicture(fileImage(project2, path3), wasThere);
  return /* @__PURE__ */ a3(Slide, { ...{ ...slide2, ...shown }, url: shown.url, missing: void 0, name: nameIn(path3) });
}
function SeenViewer({ frame: frame2, route, project: project2, file: file3, conversation, isCurrent }) {
  useStore(conversation);
  const canRead = isCurrent && !!conversation.messages;
  return /* @__PURE__ */ a3(
    Viewer,
    {
      frame: frame2,
      images: useImagesWith(route, file3),
      image: file3,
      name: void 0,
      onShow: (seen2) => goOver({ ...route, seen: seen2 }),
      draw: (file4, slide2) => /* @__PURE__ */ a3(SeenSlide, { ...{ slide: slide2, project: project2, file: file4, canRead } })
    }
  );
}
function SeenSlide({ slide: slide2, project: project2, file: file3, canRead }) {
  const [couldRead, setCouldRead] = s2(canRead);
  y2(() => {
    if (canRead) setCouldRead(true);
  }, [canRead]);
  const { url, type: type2, hasFailed, isGone, onRetry, onBroken } = usePicture(seenImage(project2, file3), couldRead);
  return /* @__PURE__ */ a3(Slide, { ...{ ...slide2, url, type: type2, hasFailed, onRetry, onBroken }, name: void 0, missing: isGone ? GONE2 : void 0 });
}
function UnsentViewer({ frame: frame2, route, outbox, image: image5 }) {
  useStore(outbox);
  const all7 = outbox.images.map(({ key: key2 }) => key2);
  return /* @__PURE__ */ a3(
    Viewer,
    {
      frame: frame2,
      images: all7.includes(image5) ? all7 : [image5],
      image: image5,
      name: outbox.images.find(({ key: key2 }) => key2 === image5)?.name,
      onShow: (unsent3) => goOver({ ...route, unsent: unsent3 }),
      draw: (image6, slide2) => /* @__PURE__ */ a3(UnsentSlide, { ...{ slide: slide2, outbox, image: image6 } })
    }
  );
}
function UnsentSlide({ slide: slide2, outbox, image: image5 }) {
  const [hasFailed, setFailed] = s2(false);
  const found2 = outbox.images.find(({ key: key2 }) => key2 === image5);
  return /* @__PURE__ */ a3(
    Slide,
    {
      ...slide2,
      hasFailed,
      name: found2?.name,
      url: found2 && !hasFailed ? urlOf(image5) : void 0,
      missing: found2 ? void 0 : texts_default.images.not_in_message.web,
      onRetry: () => setFailed(false),
      onBroken: () => setFailed(true)
    }
  );
}
var LARGEST3 = 6;
var DOUBLE_TAP2 = 2.5;
var STEP3 = 1.35;
var GAP3 = 24;
function Viewer({ frame: frame2, images: images4, image: image5, name: name8, onShow, draw: draw3 }) {
  const { isOpen: isOpen2, onLeave, onGone } = frame2;
  const page11 = _2(null);
  const surface3 = _2(null);
  const track3 = _2(null);
  const control2 = _2(void 0);
  const [saved, setSaved] = s2();
  const { before: before4, after: after2 } = besides2(images4, image5);
  const sides = { hasBefore: before4 !== void 0, hasAfter: after2 !== void 0 };
  const movement = _2(void 0);
  const speed = _2(0);
  const show = (next3) => {
    if (next3 === void 0 || !isOpen2) return void movement.current.to(0);
    onShow(next3);
  };
  const newest3 = _2({ show, before: before4, after: after2, sides, count: images4.length });
  newest3.current = { show, before: before4, after: after2, sides, count: images4.length };
  d2(() => {
    const element = surface3.current;
    const moving2 = new Movement(
      [[track3.current, (at5) => ({ transform: at5 === 0 ? "none" : `translateX(calc(${-at5} * (100% + ${GAP3}px)))` })]],
      0,
      0,
      1
    );
    movement.current = moving2;
    let pull;
    const width = () => element.offsetWidth + GAP3;
    const stop5 = followAll(element, {
      onBegin: (begun) => {
        const { sides: sides2, count: count7 } = newest3.current;
        if (begun && isForNext(begun, control2.current.scale(), count7, element.offsetWidth)) {
          pull = { from: pulledFrom(moving2.now().at, sides2), way: 0 };
          return;
        }
        if (pull) void moving2.to(0);
        pull = void 0;
        control2.current.begin();
      },
      onMove: (from, to, factor) => {
        if (!pull) return control2.current.move(from, to, factor);
        pull.way += to.x - from.x;
        moving2.put(pulledTo(pull.from - pull.way / width(), newest3.current.sides));
      },
      onEnd: (pushed, isCancelled) => {
        if (!pull) return control2.current.push(pushed);
        const { way } = pull;
        pull = void 0;
        const { show: show2, before: before5, after: after3, sides: sides2 } = newest3.current;
        const step2 = isCancelled ? 0 : stepOf(moving2.now().at, way, pushed.x, sides2);
        if (step2 === 0) return void moving2.to(0);
        speed.current = -pushed.x / width();
        show2(step2 > 0 ? after3 : before5);
      },
      onDoubleTap: (at5) => control2.current.doubleTap(at5)
    });
    return () => {
      stop5();
      moving2.put(0);
    };
  }, []);
  const last2 = _2({ image: image5, isOpen: isOpen2 });
  d2(() => {
    const { image: from, isOpen: wasOpen } = last2.current;
    last2.current = { image: image5, isOpen: isOpen2 };
    const begun = speed.current;
    speed.current = 0;
    if (from === image5) return;
    const moving2 = movement.current;
    const way = !wasOpen ? 0 : from === before4 ? -1 : from === after2 ? 1 : 0;
    moving2.put(way === 0 ? 0 : moving2.now().at + way);
    void moving2.to(0, begun);
  }, [image5, isOpen2]);
  const keepFocus2 = () => {
    const element = page11.current;
    if (element.closest("dialog").open && !element.contains(document.activeElement)) {
      element.focus({ preventScroll: true });
    }
  };
  d2(keepFocus2, [saved]);
  const onKey = (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const next3 = { ArrowLeft: before4, ArrowRight: after2 }[event.key];
    const factor = { "+": STEP3, "=": STEP3, "-": 1 / STEP3, "0": 0 }[event.key];
    if (next3 === void 0 && factor === void 0) return;
    event.preventDefault();
    if (next3 !== void 0) show(next3);
    else control2.current.zoomBy(factor);
  };
  const isAlone = images4.length < 2;
  const place9 = isAlone ? "" : `${images4.indexOf(image5) + 1} of ${images4.length}`;
  const slide2 = (one, side) => /* @__PURE__ */ a3($, { children: draw3(one, { side, control: control2, onSavable: setSaved, onChanged: keepFocus2 }) }, one);
  return /* @__PURE__ */ a3(
    Above,
    {
      ...{ isOpen: isOpen2, onLeave, onGone, onKey },
      name: [name8 ? `Image: ${name8}` : texts_default.task.image.web, place9].filter(Boolean).join(", "),
      children: /* @__PURE__ */ a3("div", { ref: page11, class: page9, tabIndex: -1, autofocus: true, children: [
        /* @__PURE__ */ a3("div", { ref: surface3, class: surface2, children: /* @__PURE__ */ a3("div", { ref: track3, class: track, children: [
          slide2(image5, "visible"),
          before4 !== void 0 && slide2(before4, "before"),
          after2 !== void 0 && slide2(after2, "after")
        ] }) }),
        /* @__PURE__ */ a3("p", { class: count6, role: "status", children: place9 }),
        !isAlone && /* @__PURE__ */ a3($, { children: [
          /* @__PURE__ */ a3(Beside, { look: before3, name: texts_default.images.previous_button.web, isEnd: before4 === void 0, onOpen: () => show(before4), children: /* @__PURE__ */ a3(BackIcon, {}) }),
          /* @__PURE__ */ a3(Beside, { look: after, name: texts_default.images.next_button.web, isEnd: after2 === void 0, onOpen: () => show(after2), children: /* @__PURE__ */ a3(NextIcon, {}) })
        ] }),
        saved && /* @__PURE__ */ a3(
          "a",
          {
            class: `${button6} ${download}`,
            href: saved.url,
            download: saved.name,
            "aria-label": texts_default.images.download_button.web,
            title: texts_default.images.download_button.web,
            children: /* @__PURE__ */ a3(DownloadIcon, {})
          }
        ),
        /* @__PURE__ */ a3("button", { class: `${button6} ${close3}`, type: "button", "aria-label": texts_default.buttons.close.web, title: texts_default.buttons.close.web, onClick: onLeave, children: /* @__PURE__ */ a3(CrossIcon, {}) })
      ] })
    }
  );
}
function Beside({ look, name: name8, isEnd, onOpen, children }) {
  return /* @__PURE__ */ a3(
    "button",
    {
      class: `${button6} ${look}`,
      type: "button",
      "aria-label": name8,
      title: name8,
      "aria-disabled": isEnd,
      onClick: () => !isEnd && onOpen(),
      children
    }
  );
}
var LOOKS7 = { before: slideBefore, visible: "", after: slideAfter };
function Slide(props) {
  const { side, control: control2, onSavable, onChanged, name: name8, url, type: type2, hasFailed, missing, onRetry, onBroken } = props;
  const isVisible2 = side === "visible";
  const surface3 = _2(null);
  const element = _2(null);
  const size2 = _2({ width: 1, height: 1 });
  const [loaded, setLoaded] = s2();
  const [camera] = s2(() => new Camera(() => {
    const { x: x3, y: y3, scale } = camera.now();
    if (element.current) element.current.style.transform = `translate(${x3}px, ${y3}px) scale(${scale})`;
  }));
  const kept = (view) => {
    const place9 = (at5, length, room2) => length <= room2 ? (room2 - length) / 2 : Math.min(0, Math.max(room2 - length, at5));
    const { offsetWidth, offsetHeight } = surface3.current;
    return {
      scale: view.scale,
      x: place9(view.x, size2.current.width * view.scale, offsetWidth),
      y: place9(view.y, size2.current.height * view.scale, offsetHeight)
    };
  };
  const zoomed = (at5, factor) => {
    const isThere = !!element.current?.naturalWidth;
    return isThere ? zoom(camera.now(), at5, factor, 1, LARGEST3) : camera.now();
  };
  const fit2 = () => {
    const { offsetWidth, offsetHeight } = surface3.current;
    const picture2 = element.current;
    if (!picture2?.naturalWidth) return;
    const { naturalWidth, naturalHeight } = picture2;
    const part6 = Math.min(1, offsetWidth / naturalWidth, offsetHeight / naturalHeight);
    size2.current = { width: naturalWidth * part6, height: naturalHeight * part6 };
    picture2.style.width = `${size2.current.width}px`;
    picture2.style.height = `${size2.current.height}px`;
    camera.put(kept({ scale: 1, x: 0, y: 0 }));
  };
  d2(() => {
    const observer = new ResizeObserver(fit2);
    observer.observe(surface3.current);
    return () => {
      observer.disconnect();
      camera.end();
    };
  }, []);
  d2(() => {
    if (!isVisible2) return fit2();
    control2.current = {
      scale: () => camera.now().scale,
      begin: () => camera.end(),
      move: (from, to, factor) => {
        const view = zoomed(from, factor);
        camera.put(kept({ ...view, x: view.x + to.x - from.x, y: view.y + to.y - from.y }));
      },
      push: (speed) => camera.push(speed, kept),
      doubleTap: (at5) => camera.glide(kept(zoomed(at5, camera.now().scale > 1.01 ? 0 : DOUBLE_TAP2))),
      zoomBy: (factor) => {
        const { offsetWidth, offsetHeight } = surface3.current;
        camera.glide(kept(zoomed({ x: offsetWidth / 2, y: offsetHeight / 2 }, factor)));
      }
    };
  }, [isVisible2]);
  const isSavable = url !== void 0 && url === loaded && type2 !== void 0;
  d2(() => {
    if (isVisible2) onSavable(isSavable ? { url, name: savedName(name8, type2) } : void 0);
  }, [isVisible2, isSavable, url, name8, type2]);
  d2(() => {
    if (isVisible2) onChanged();
  }, [isVisible2, hasFailed, isSavable]);
  const text15 = hasFailed ? `${name8 ?? "The image"} could not be loaded.` : url ? "" : missing ?? texts_default.images.loading.web;
  return /* @__PURE__ */ a3("div", { ref: surface3, class: `${slide} ${LOOKS7[side]}`, inert: !isVisible2, children: [
    url && /* @__PURE__ */ a3(
      "img",
      {
        ref: element,
        class: image4,
        src: url,
        alt: name8 ?? "",
        onLoad: () => {
          fit2();
          setLoaded(url);
        },
        onError: onBroken
      }
    ),
    text15 && /* @__PURE__ */ a3("div", { class: text13, role: "status", children: [
      /* @__PURE__ */ a3("p", { children: text15 }),
      hasFailed && /* @__PURE__ */ a3("button", { class: key, type: "button", onClick: onRetry, children: texts_default.buttons.try_again })
    ] })
  ] });
}

// src/project.tsx
function ProjectPage(props) {
  const { id, isOpen: isOpen2, isShown, route, isCovered, files: files4, idea, cards: cards2, decide: decide2, onIdeaCount, onPlanning, onCanCover, onNotPaired } = props;
  const [hasSheet, setHasSheet] = s2(false);
  const isConnected = isShown || hasSheet;
  const [connection, heard, conversation] = useLive(id, isConnected, onNotPaired, "place");
  const { project: project2, overview } = heard;
  const now2 = status(connection, heard);
  const isCurrent = now2[0] === "good";
  const isOld = useLooksOld(now2, isConnected);
  const old4 = isOld ? old : "";
  const isRunning = project2?.state !== "stopped";
  const page11 = _2(null);
  const title12 = _2(null);
  const map = _2(null);
  useCovered({ page: page11, title: title12 });
  useKeptScroll(map, `plan ${id}`);
  const isPlanning = isCurrent && !!project2?.planning;
  y2(() => onPlanning(isPlanning), [isPlanning]);
  const { isInbox, isPlanner, isIdeas, isFiles, view } = route;
  const { ideas } = heard;
  const isIdea = isShown && isOpen2 && !!isIdeas && isCurrent && !!ideas?.some((one) => one.id === idea);
  const openIdea = typeof idea === "number" ? idea : void 0;
  const talk3 = useIdeaTalk(id, openIdea, isIdea);
  const [seenDraft, compareFromNow] = useSeenDraft(id, openIdea, talk3.drafted);
  const seenIdeas = useSeenIdeas(id, ideas, isIdea ? openIdea : void 0);
  const ideaCount = ideas && waitingIdeas(ideas, seenIdeas);
  y2(
    () => onIdeaCount(ideaCount === void 0 ? void 0 : { number: ideaCount, isCurrent, isOld }),
    [ideaCount, isCurrent, isOld]
  );
  const hasArchitect = !!heard.architect?.is_there;
  const imagesOf = isIdeas ? talk3.conversation : conversation;
  const place9 = { project: id, isInbox, isPlanner, isIdeas, idea: route.idea, isFiles, ...filesPlaceOf(route), view };
  const below2 = A2(() => ({ ...route, seen: void 0 }), [route]);
  const [sheet2, frame2] = useSheet(below2, place9, now2);
  const [above5, imageFrame] = useSheet(route, below2, now2);
  y2(() => setHasSheet(!!sheet2), [!!sheet2]);
  const review2 = _2(void 0);
  if (sheet2?.review !== void 0) review2.current = sheet2.review;
  else if (reviewAbove() !== review2.current) review2.current = void 0;
  const reviewFrame = sheet2?.review !== void 0 ? frame2 : { isOpen: false, onLeave: () => {
  }, onGone: () => {
  }, status: now2 };
  const readsPaths = isPlanner || route.idea !== void 0 || isFiles || review2.current !== void 0;
  const [list9, listAgain] = useFileList(id, heard.sections, isOpen2 && isCurrent && isRunning && !!readsPaths);
  const known3 = list9.files?.known;
  const inMessages = A2(() => ({ project: id, known: known3 }), [id, known3]);
  const inReview = A2(() => ({ project: id, known: known3, isFromReview: true }), [id, known3]);
  const isPlan = isOpen2 && !isPlanner && !isIdeas && !isFiles;
  const limits2 = isRunning ? heard.limits : void 0;
  const areLimitsOld = useLooksOld(now2, isConnected, !!heard.areLimitsNew);
  useTop("project", { ...topOf(project2, now2), limits: limits2, areLimitsOld });
  const hasTasks = heard.sections?.some(({ open: open9, finished: finished3 }) => [...open9, ...finished3].some(({ task: task3 }) => task3 !== null));
  const hasSwitch = !!view || isRunning && hasTasks !== false;
  const decisions = isRunning ? heard.decisions : void 0;
  const hasNew2 = !!decisions && decisions.unread > 0;
  const viewOf = (name8) => ({
    isOpen: view === name8,
    isReplaced: !!view && view !== name8,
    hasKeys: isPlan && view === name8 && !frame2.isOpen && !isCovered,
    isActive: isPlan && view === name8,
    project: id,
    isStopped: !isRunning,
    heard,
    isCurrent,
    isOld
  });
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3(Place, { isCurrent: isPlan, children: /* @__PURE__ */ a3("main", { ref: page11, class: page7, children: [
      /* @__PURE__ */ a3(BarRow, { bar: title12, hasOwnGround: true, children: (hasSwitch || hasNew2) && /* @__PURE__ */ a3($, { children: [
        hasSwitch && /* @__PURE__ */ a3(ViewSwitch, { project: id, view }),
        hasNew2 && /* @__PURE__ */ a3(NewDecisions, { place: { project: id, view }, unread: decisions.unread })
      ] }) }),
      /* @__PURE__ */ a3("div", { class: list7, inert: !!view, "data-view": true, children: [
        /* @__PURE__ */ a3("div", { class: `${rowGround} ${behind2}` }),
        /* @__PURE__ */ a3("div", { ref: map, class: tasks, children: [
          project2 && /* @__PURE__ */ a3(
            Content2,
            {
              project: project2,
              heard,
              isCurrent,
              isOld,
              onShow: (task3) => map.current && showTask(map.current, task3)
            }
          ),
          /* @__PURE__ */ a3("div", { class: old4, children: [
            isRunning && isEmpty(heard) && /* @__PURE__ */ a3(TasksShape, {}),
            decisions?.has_any && !hasNew2 && /* @__PURE__ */ a3(AllDecisions, { place: { project: id } })
          ] })
        ] })
      ] }),
      /* @__PURE__ */ a3(GraphPage, { ...viewOf("graph") }),
      /* @__PURE__ */ a3(BoardPage, { ...viewOf("board") })
    ] }) }),
    /* @__PURE__ */ a3(Place, { isCurrent: isOpen2 && !!isPlanner, children: /* @__PURE__ */ a3(Paths.Provider, { value: inMessages, children: /* @__PURE__ */ a3(
      PlannerPage,
      {
        ...{ id, project: project2, conversation },
        isActive: isOpen2 && !!isPlanner,
        questions: heard.questions,
        architect: heard.architect,
        status: now2,
        isOld
      }
    ) }) }),
    /* @__PURE__ */ a3(Place, { isCurrent: isOpen2 && !!isIdeas, children: /* @__PURE__ */ a3(Paths.Provider, { value: inMessages, children: /* @__PURE__ */ a3(
      IdeasPage,
      {
        ...{ id, idea, heard, talk: talk3, view, isOld, areLimitsOld },
        seen: seenIdeas,
        onTell: compareFromNow,
        isActive: isOpen2 && !!isIdeas,
        isCovered: isCovered || !!sheet2 || !!above5,
        status: now2
      }
    ) }) }),
    /* @__PURE__ */ a3(Place, { isCurrent: isOpen2 && !!isFiles, children: /* @__PURE__ */ a3(
      FilesPage,
      {
        ...{ id, project: project2, limits: limits2, areLimitsOld, view, list: list9, onCanCover, isOld },
        place: files4,
        isActive: isOpen2 && !!isFiles,
        status: now2,
        onListAgain: listAgain
      }
    ) }),
    project2 && sheet2?.image !== void 0 && /* @__PURE__ */ a3(ImageViewer, { ...{ frame: frame2, isCurrent }, route: sheet2, conversation: imagesOf, project: id, image: sheet2.image }, "image"),
    project2 && isRunning && sheet2?.picture !== void 0 && /* @__PURE__ */ a3(FileViewer, { ...{ frame: frame2, isCurrent }, project: id, path: sheet2.picture }, sheet2.picture),
    sheet2?.unsent !== void 0 && /* @__PURE__ */ a3(UnsentViewer, { frame: frame2, route: sheet2, outbox: outboxAt(id, route), image: sheet2.unsent }, "unsent"),
    project2 && sheet2?.usage && /* @__PURE__ */ a3(UsageSheet, { ...{ frame: frame2, isOld }, windows: limits2, isStopped: !isRunning, children: /* @__PURE__ */ a3(Graphs, { ...{ project: project2, isCurrent, isOld, place: place9 }, sections: heard.sections }) }, "usage"),
    project2 && sheet2?.decisions && /* @__PURE__ */ a3(
      DecisionsSheet,
      {
        ...{ frame: frame2, place: place9, isCurrent, decisions },
        project: id,
        isStopped: !isRunning,
        sections: heard.sections
      },
      "decisions"
    ),
    project2 && sheet2?.fresh && /* @__PURE__ */ a3(FreshSheet, { ...{ frame: frame2, project: project2, isCurrent, decide: decide2, conversation } }, "fresh"),
    project2 && typeof sheet2?.idea === "number" && sheet2.part && /* @__PURE__ */ a3(
      IdeaSheet,
      {
        ...{ frame: frame2, project: project2, isCurrent, decide: decide2, talk: talk3 },
        place: { project: id, isIdeas: true, idea: sheet2.idea, view },
        part: sheet2.part,
        idea: ideas?.find((one) => one.id === sheet2.idea),
        seen: seenDraft,
        onTold: compareFromNow
      },
      addressOf(sheet2)
    ),
    project2 && typeof sheet2?.idea === "number" && sheet2.question && /* @__PURE__ */ a3(
      QuestionSheet,
      {
        ...{ frame: frame2, project: project2, decide: decide2, hasArchitect },
        isCurrent: isCurrent && !!talk3.questions,
        chat: { project: id, isIdeas: true, idea: sheet2.idea, view },
        place: sheet2.question,
        questions: talk3.questions,
        idea: sheet2.idea,
        onAnswer: compareFromNow
      },
      addressOf(sheet2)
    ),
    project2 && sheet2?.question && sheet2.idea === void 0 && /* @__PURE__ */ a3(
      QuestionSheet,
      {
        ...{ frame: frame2, project: project2, isCurrent, decide: decide2, hasArchitect },
        chat: { project: id, isPlanner: true, view },
        place: sheet2.question,
        questions: heard.questions
      },
      addressOf(sheet2)
    ),
    project2 && sheet2?.proposal !== void 0 && /* @__PURE__ */ a3(
      PlanSheet,
      {
        ...{ frame: frame2, project: project2, isCurrent, decide: decide2, hasArchitect },
        chat: { project: id, isPlanner: true, view },
        id: sheet2.proposal,
        proposals: heard.proposals
      },
      addressOf(sheet2)
    ),
    project2 && sheet2?.approach && /* @__PURE__ */ a3(
      ApproachSheet,
      {
        ...{ frame: frame2, project: project2, isCurrent, decide: decide2 },
        place: sheet2.approach,
        approaches: heard.approaches,
        decided: heard.decisions?.approaches
      },
      addressOf(sheet2)
    ),
    project2 && sheet2?.task !== void 0 && // The same for all tasks, because one leads to another.
    /* @__PURE__ */ a3(
      TaskSheet,
      {
        ...{ frame: frame2, project: project2, place: place9, view, isCurrent, cards: cards2 },
        task: sheet2.task,
        sections: heard.sections,
        overview
      },
      "task"
    ),
    project2 && review2.current !== void 0 && /* @__PURE__ */ a3(Paths.Provider, { value: inReview, children: /* @__PURE__ */ a3(
      ReviewSheet,
      {
        ...{ project: project2, isCurrent, decide: decide2 },
        frame: reviewFrame,
        work: review2.current,
        reviews: heard.reviews,
        sections: heard.sections
      }
    ) }, `review ${review2.current}`),
    project2 && sheet2?.failure !== void 0 && /* @__PURE__ */ a3(
      FailedSheet,
      {
        ...{ frame: frame2, project: project2, place: place9, isCurrent, decide: decide2 },
        work: sheet2.failure,
        failures: heard.failures,
        sections: heard.sections
      },
      addressOf(sheet2)
    ),
    project2 && above5?.seen !== void 0 && /* @__PURE__ */ a3(
      SeenViewer,
      {
        route: above5,
        isCurrent,
        conversation: imagesOf,
        frame: imageFrame,
        project: id,
        file: above5.seen
      },
      "seen"
    )
  ] });
}
function Content2({ project: project2, heard, isCurrent, isOld, onShow }) {
  const { overview, sections } = heard;
  if (project2.state === "stopped") {
    return /* @__PURE__ */ a3("div", { class: `${stopped} ${isOld ? old : ""}`, children: [
      /* @__PURE__ */ a3("p", { children: texts_default.plan.stopped.web }),
      project2.problem && /* @__PURE__ */ a3("p", { class: `can-select ${COLORS.bad}`, children: project2.problem })
    ] });
  }
  const { agents, with_architect: handed2 } = overview ?? {};
  return /* @__PURE__ */ a3(PlanMap, { of: project2, ...{ agents, handed: handed2, sections, isCurrent, isOld, onShow } });
}

// src/decided.ts
var SHOWN = 1700;
var LEAVING2 = 160;
var LONGEST6 = 3e3;
var waitsForUser = ({ result: result3, architectSince }) => !result3 && architectSince === void 0;
var SENT = 25;
var FAILED = [40, 70, 40];
async function feel(carryOut2) {
  const failed9 = await carryOut2();
  navigator.vibrate?.(failed9 === void 0 ? SENT : FAILED);
  return failed9;
}
var sleep3 = (time4) => new Promise((resolve) => setTimeout(resolve, time4));
function follow4(handed2, projects) {
  const next3 = handed2.flatMap((one) => {
    const now2 = projects.find(({ project: project2 }) => project2 === one.item.project);
    const isIn = (needs4) => !!needs4?.some((need) => keyOf6(need) === keyOf6(one.item.need));
    if (isIn(now2?.with_architect)) return [one.isThere ? one : { ...one, isThere: true }];
    return one.isThere && isIn(now2?.needs) ? [] : [one];
  });
  return next3.length === handed2.length && next3.every((one, index) => one === handed2[index]) ? handed2 : next3;
}
function useDecided(projects, isInInbox) {
  const [decided3, setDecided] = s2([]);
  const [handed2, setHanded] = s2([]);
  y2(() => setHanded((all7) => isInInbox ? follow4(all7, projects) : all7.length > 0 ? [] : all7), [projects, isInInbox]);
  const items2 = projects.flatMap(({ project: project2, name: name8, needs: needs4 }) => needs4.map((need) => ({ key: `${project2} ${keyOf6(need)}`, project: project2, name: name8, need })));
  const decideIn = (project2) => async (about9, result3, carryOut2) => {
    const isIt = (item5) => !!about9 && item5.project === project2 && !!item5.need.about && isSame2(item5.need.about, about9);
    const place9 = items2.findIndex(isIt);
    const before4 = handed2.find(({ item: item5 }) => isIt(item5));
    const item4 = items2[place9] ?? before4?.item;
    if (!item4) return feel(carryOut2);
    const index = place9 < 0 ? before4.index : place9;
    const others2 = (all7) => all7.filter((one) => one.item.key !== item4.key);
    if (result3 === null) {
      if (!isInInbox) return feel(carryOut2);
      setHanded((all7) => [...others2(all7), { item: item4, index, isThere: false }]);
      const failed10 = await feel(carryOut2);
      if (failed10 !== void 0) setHanded(others2);
      return failed10;
    }
    const enter = (phase) => setDecided((all7) => [...others2(all7), { item: item4, index, result: result3, phase }]);
    enter("sending");
    const failed9 = await feel(carryOut2);
    if (failed9 !== void 0) {
      setDecided(others2);
      return failed9;
    }
    setHanded(others2);
    void (async () => {
      enter("decided");
      await sleep3(SHOWN);
      enter("leaving");
      await sleep3(LEAVING2);
      enter("gone");
      await sleep3(LONGEST6);
      setDecided(others2);
    })();
    return void 0;
  };
  return [cardsOf(items2, decided3, handed2, projects), decideIn];
}
function cardsOf(items2, decided3, handed2, projects) {
  const isIn = (all7, key2) => all7.some(({ item: item4 }) => item4.key === key2);
  const cards2 = items2.filter(({ key: key2 }) => !isIn(decided3, key2));
  const others2 = handed2.flatMap(({ item: item4, index }) => {
    const isShown = items2.some(({ key: key2 }) => key2 === item4.key) || isIn(decided3, item4.key);
    return isShown ? [] : [{ index, card: handedCard(item4, projects) }];
  });
  for (const { item: item4, index, result: result3, phase } of decided3) {
    if (phase === "gone") continue;
    const card6 = phase === "sending" ? item4 : { ...item4, result: result3, isLeaving: phase === "leaving" };
    others2.push({ index, card: card6 });
  }
  for (const { index, card: card6 } of others2.sort((a4, b) => a4.index - b.index)) cards2.splice(index, 0, card6);
  return cards2;
}
function handedCard(item4, projects) {
  const now2 = projects.find(({ project: project2 }) => project2 === item4.project);
  const need = now2?.with_architect.find((need2) => keyOf6(need2) === keyOf6(item4.need));
  if (need) return { ...item4, architectSince: need.since };
  return now2 ? { ...item4, result: "Decided", wasHanded: true } : { ...item4, architectSince: null };
}
function isSame2(one, other2) {
  return nameOf6(one) === nameOf6(other2);
}
function nameOf6(about9) {
  const work2 = about9.type === "question" ? about9.work : "";
  const version2 = about9.type === "approach" ? about9.version : "";
  return `${about9.type} ${work2} ${about9.id} ${version2}`;
}
function keyOf6({ words: words2, title: title12, about: about9 }) {
  if (!about9) return `${words2} ${title12}`;
  return `${words2} ${nameOf6(about9)}`;
}

// src/inbox.module.css
var page10 = "inbox_page";
var problem7 = "inbox_problem";
var content5 = "inbox_content";
var scope = "inbox_scope";
var item3 = "inbox_item";
var card5 = "inbox_card";
var open8 = "inbox_open";
var kind2 = "inbox_kind";
var words = "inbox_words";
var decided2 = "inbox_decided";
var deciding4 = "inbox_deciding";
var leaving3 = "inbox_leaving";
var hint5 = "inbox_hint";
var nothing2 = "inbox_nothing";
var shape = "inbox_shape";

// src/inbox.tsx
var PROJECTS = { projects: true };
function Inbox({ isShown, current: current3, cards: cards2, viewOf, opening, problem: problem9, onList, onNotPaired }) {
  const [connection, heard] = useLive(null, isShown, onNotPaired, "inbox");
  const { projects, last: last2, limits: limits2, areLimitsNew } = heard;
  y2(() => {
    if (last2?.type === "projects") onList(last2.projects);
  }, [last2]);
  const page11 = _2(null);
  const title12 = _2(null);
  useCovered({ page: page11, title: title12 });
  useKeptScroll(page11, "inbox");
  const [chosen3, setChosen] = s2(knownScope);
  const choose = (scope3) => {
    keepScope(scope3);
    setChosen(scope3);
  };
  const now2 = status(connection, heard);
  const project2 = projects?.find(({ id }) => id === current3);
  const scope2 = project2 ? chosen3 : "all";
  const isLost = !!last2 && !!problemIn(last2);
  const isCurrent = waiting2.isCurrent && !isLost;
  const isOld = waiting2.isOld || isLost;
  const areLimitsOld = useLooksOld(now2, isShown, !!areLimitsNew);
  const kept = _2(void 0);
  if (waiting2.projects && !(isLost && kept.current)) kept.current = { open: waiting2.projects, cards: cards2 };
  const open9 = kept.current?.open.filter((one) => scope2 === "all" || one.project === current3);
  const all7 = kept.current?.cards ?? [];
  const own4 = all7.filter((card6) => card6.project === current3);
  const shown = scope2 === "all" ? all7 : own4;
  const seen2 = isShown && isCurrent ? open9?.map((one) => one.project) ?? [] : [];
  y2(() => {
    tidy2.show(seen2);
    return () => tidy2.show([]);
  }, [seen2.join()]);
  const isListed = !!projects;
  const before4 = A2(() => isListed || current3 === void 0 ? void 0 : known(current3).project, [isListed, current3, isShown]);
  useTop("inbox", {
    ...current3 === void 0 ? { title: texts_default.projects.title.web, state: projects ? countOf3(projects) : now2[1], status: now2 } : topOf(project2 ?? before4, now2),
    limits: limits2,
    areLimitsOld
  });
  return /* @__PURE__ */ a3("main", { ref: page11, class: page10, "aria-label": texts_default.places.inbox.web, children: [
    /* @__PURE__ */ a3(BarRow, { bar: title12, children: project2 && /* @__PURE__ */ a3("div", { class: switch2, role: "group", "aria-label": texts_default.inbox.what_it_shows.web, children: [
      /* @__PURE__ */ a3(ScopeButton, { name: texts_default.inbox.all_projects_button.web, cards: all7, isChosen: scope2 === "all", onChoose: () => choose("all") }),
      /* @__PURE__ */ a3(ScopeButton, { name: nameOf2(project2), cards: own4, isChosen: scope2 === "current", onChoose: () => choose("current") })
    ] }) }),
    /* @__PURE__ */ a3("p", { class: `can-select ${problem7} ${COLORS.bad}`, role: "alert", children: problem9 }),
    /* @__PURE__ */ a3("div", { class: `${content5} ${isOld ? old : ""}`, children: shown.length > 0 ? /* @__PURE__ */ a3(Cards, { cards: shown, projects, viewOf }) : /* @__PURE__ */ a3(Nothing, { ...nothing3() }) })
  ] });
  function nothing3() {
    if (projects?.length === 0) return { title: texts_default.projects.empty.web, text: texts_default.projects.how_to_open.web };
    if (!open9) return isLost ? {} : { isUnknown: true };
    if (opening !== void 0 && opening === current3) return { title: `Opening ${project2 ? nameOf2(project2) : "the project"}...` };
    if (current3 !== void 0 && open9.length > 0) {
      return { title: texts_default.inbox.empty.web, text: scope2 === "all" ? texts_default.inbox.empty_in_all.web : `Nothing waits in ${nameOf2(project2)}.`, isGood: true };
    }
    const isOnlyOther = scope2 === "current" && waiting2.projects?.length !== 0;
    return {
      title: isOnlyOther ? `${nameOf2(project2)} is not open.` : open9.length > 0 ? texts_default.inbox.not_open_here.web : texts_default.inbox.none_open.web,
      text: project2?.state === "stopped" ? `${nameOf2(project2)} is stopped. Start it, or choose another project, to see what needs you.` : texts_default.inbox.choose_project.web,
      hasButton: true
    };
  }
}
var countOf3 = ({ length }) => `${length} ${length === 1 ? "project" : "projects"}`;
function ScopeButton({ name: name8, cards: cards2, isChosen, onChoose }) {
  const count7 = cards2.filter(waitsForUser).length;
  return /* @__PURE__ */ a3("button", { class: `${link5} ${scope}`, type: "button", "aria-pressed": isChosen, onClick: onChoose, children: [
    /* @__PURE__ */ a3("span", { children: name8 }),
    count7 > 0 && /* @__PURE__ */ a3("b", { children: count7 })
  ] });
}
function Nothing({ title: title12, text: text15, isGood, isUnknown, hasButton }) {
  if (isUnknown) return /* @__PURE__ */ a3("div", { class: shape, "aria-hidden": "true", children: [
    /* @__PURE__ */ a3(CardShape, {}),
    /* @__PURE__ */ a3(CardShape, {})
  ] });
  if (!title12) return null;
  return /* @__PURE__ */ a3("div", { class: nothing2, children: [
    /* @__PURE__ */ a3("h2", { class: isGood ? COLORS.good : void 0, children: [
      isGood && /* @__PURE__ */ a3(TickIcon, {}),
      title12
    ] }),
    text15 && /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: text15 }),
    hasButton && /* @__PURE__ */ a3(PageLink, { class: key, to: PROJECTS, children: texts_default.inbox.show_projects_button.web })
  ] });
}
function Cards({ cards: cards2, projects, viewOf }) {
  const routeTo2 = ({ project: project2, need, wasHanded }) => {
    if (wasHanded) return { project: project2, isPlanner: true, view: viewOf(project2) };
    const sheet2 = sheetOf(project2, need);
    return sheet2 && { ...inInbox(sheet2), view: viewOf(project2) };
  };
  return /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("ul", { children: cards2.map((card6) => /* @__PURE__ */ a3(
      NeedCard,
      {
        card: card6,
        to: routeTo2(card6),
        project: projects?.find(({ id }) => id === card6.project)
      },
      card6.key
    )) }),
    cards2.some((card6) => !routeTo2(card6)) && /* @__PURE__ */ a3("p", { class: hint5, children: texts_default.inbox.decide_in_tui.web })
  ] });
}
function NeedCard({ card: card6, to, project: project2 }) {
  const { need, name: name8, result: result3, isLeaving, architectSince, wasHanded } = card6;
  const item4 = _2(null);
  const isDecided = result3 !== void 0;
  const isDeciding = architectSince !== void 0;
  const since = isDeciding ? architectSince : need.since;
  const leads = to && (!isDecided || wasHanded);
  y2(() => {
    if (isDecided) item4.current?.scrollIntoView({ block: "nearest" });
  }, [isDecided]);
  const [, KindIcon] = SIGNS[need.icon];
  const content6 = /* @__PURE__ */ a3($, { children: [
    /* @__PURE__ */ a3("p", { class: kind2, children: [
      isDecided ? /* @__PURE__ */ a3(TickIcon, {}) : /* @__PURE__ */ a3(KindIcon, {}),
      /* @__PURE__ */ a3("span", { class: words, children: [
        isDecided ? result3 : isDeciding ? decidingWords(project2) : need.words,
        " · ",
        name8
      ] }),
      !isDecided && /* @__PURE__ */ a3(ElapsedTime, { time: since === null ? null : { type: "since", at: since } })
    ] }),
    /* @__PURE__ */ a3("h2", { class: need.about ? void 0 : "can-select", children: [
      /* @__PURE__ */ a3(TaskNumbers, { tasks: need.tasks }),
      need.title
    ] })
  ] });
  const look = `${card5} ${leads ? open8 : ""} ${isDecided ? decided2 : isDeciding ? deciding4 : ""}`;
  return /* @__PURE__ */ a3("li", { ref: item4, class: `${item3} ${isLeaving ? leaving3 : ""}`, children: leads ? /* @__PURE__ */ a3(PageLink, { class: look, to, children: content6 }) : /* @__PURE__ */ a3("div", { class: look, role: isDecided ? "status" : void 0, children: content6 }) });
}

// src/notifications.module.css
var box7 = "notifications_box";
var switch3 = "notifications_switch";
var track2 = "notifications_track";
var knob = "notifications_knob";
var text14 = "notifications_text";
var test = "notifications_test";
var button7 = "notifications_button";

// src/push.ts
var WANTED = "notifications";
var PATIENCE5 = 15e3;
var SUBSCRIBING = 3e4;
var STARTING = 1e4;
var LOOK_AGAIN = 3e3;
var NO_ANSWER6 = texts_default2.connection.no_answer_try_again.web;
var NOT_REACHED = texts_default2.notification_settings.no_push_service.web;
var NO_WORKER = texts_default2.notification_settings.not_ready.web;
var DENIED = texts_default2.notification_settings.blocked.web;
var NOT_ALLOWED = texts_default2.notification_settings.not_allowed.web;
var Problem3 = class extends Error {
};
function impossible() {
  if (isLocal) return texts_default2.notification_settings.at_localhost.web;
  if ("serviceWorker" in navigator && "PushManager" in window && "Notification" in window) return;
  const isApple = /iPhone|iPad/.test(navigator.userAgent) || /Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1;
  const isInstalled = matchMedia("(display-mode: standalone)").matches;
  return isApple && !isInstalled ? texts_default2.notification_settings.not_installed.web : texts_default2.notification_settings.unsupported.web;
}
async function ask4(asked) {
  let answer3;
  try {
    const init = { body: JSON.stringify(asked), signal: AbortSignal.timeout(PATIENCE5) };
    answer3 = await (await request("/api/notifications", init)).json();
  } catch {
    throw new Problem3(NO_ANSWER6);
  }
  if (answer3.type === "notifications") return answer3.state;
  throw new Problem3(problemIn(answer3)?.[1] ?? NO_ANSWER6);
}
function within(time4, promise, problem9) {
  let timer4;
  const late = new Promise((_3, reject2) => {
    timer4 = setTimeout(() => reject2(new Problem3(problem9)), time4);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer4));
}
var encode3 = (bytes) => btoa(String.fromCharCode(...new Uint8Array(bytes ?? new ArrayBuffer(0)))).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
async function manager() {
  return (await within(STARTING, navigator.serviceWorker.ready, NO_WORKER)).pushManager;
}
async function unsubscribe() {
  const registration = await navigator.serviceWorker.getRegistration();
  await (await registration?.pushManager.getSubscription())?.unsubscribe();
}
async function subscribe(server) {
  const push2 = await manager();
  let own4 = await push2.getSubscription();
  const isOurs = own4 && encode3(own4.options.applicationServerKey) === server.key;
  if (own4 && isOurs && own4.endpoint === server.endpoint) return server;
  if (own4 && (!isOurs || server.endpoint === null)) {
    await own4.unsubscribe();
    own4 = null;
  }
  if (!own4) {
    const options2 = { userVisibleOnly: true, applicationServerKey: server.key };
    const subscribing = push2.subscribe(options2).catch((error) => {
      console.warn("The browser could not subscribe:", error);
      const isDenied = error instanceof DOMException && error.name === "NotAllowedError";
      throw new Problem3(isDenied ? DENIED : NOT_REACHED);
    });
    own4 = await within(SUBSCRIBING, subscribing, NOT_REACHED);
  }
  const subscription = {
    endpoint: own4.endpoint,
    public_key: encode3(own4.getKey("p256dh")),
    secret: encode3(own4.getKey("auth"))
  };
  return ask4({ type: "turn_on", subscription });
}
var Push = class extends Store {
  impossible = impossible();
  /** Nothing until the server has answered. */
  server;
  problem = "";
  /** A check must not take it away before the user has read it. */
  isFromTap = false;
  /** What happens now because of a tap. */
  doing;
  /** One after the other, because each changes the same subscription. */
  last = Promise.resolve();
  timer;
  get isWanted() {
    return localStorage.getItem(WANTED) !== null;
  }
  /** What is true, and not only what the user wants. */
  get isOn() {
    return this.isWanted && Notification.permission === "granted" && !!this.server?.endpoint;
  }
  /** What the user has to allow first. */
  get refusal() {
    if (Notification.permission === "denied") return DENIED;
    return this.isWanted && Notification.permission === "default" ? NOT_ALLOWED : void 0;
  }
  /** Compares everything, and repairs what is different. Never asks the user. */
  check() {
    if (this.impossible || !isPaired()) return;
    void this.next(async () => {
      let server = await ask4({ type: "read" });
      this.server = server;
      if (server.test.type === "ended") localStorage.removeItem(WANTED);
      if (this.isWanted && Notification.permission === "granted") {
        server = await subscribe(server);
      } else {
        await unsubscribe();
        if (server.endpoint !== null) server = await ask4({ type: "turn_off" });
      }
      this.show(server);
    });
  }
  /** Call it directly in the tap, or the browser does not ask. */
  turnOn() {
    if (this.doing) return;
    const asking = Notification.requestPermission();
    void this.next(async () => {
      const permission = await asking;
      if (permission !== "granted") throw new Problem3(permission === "denied" ? DENIED : NOT_ALLOWED);
      const server = await subscribe(await ask4({ type: "read" }));
      localStorage.setItem(WANTED, "on");
      this.show(server);
      this.show(await ask4({ type: "test" }));
    }, "on");
  }
  turnOff() {
    if (this.doing) return;
    localStorage.removeItem(WANTED);
    void this.next(async () => {
      await unsubscribe();
      this.show(await ask4({ type: "turn_off" }));
    }, "off");
  }
  testLater() {
    if (this.doing) return;
    void this.next(async () => this.show(await ask4({ type: "test_later" })), "test");
  }
  /** The device is not connected any more. */
  forget() {
    localStorage.removeItem(WANTED);
    this.server = void 0;
    if (!this.impossible) void this.next(unsubscribe);
  }
  show(server) {
    this.server = server;
    clearTimeout(this.timer);
    if (server.test.type === "ended") localStorage.removeItem(WANTED);
    if (server.test.type === "waiting") this.timer = setTimeout(() => this.check(), LOOK_AGAIN);
    this.changed();
  }
  next(step2, doing) {
    if (doing) this.doing = doing;
    this.changed();
    const run = async () => {
      const release4 = hold();
      try {
        await step2();
        if (doing || !this.isFromTap) this.problem = "";
      } catch (error) {
        console.warn("Notifications:", error);
        this.problem = error instanceof Problem3 ? error.message : NOT_REACHED;
        this.isFromTap = doing !== void 0;
      } finally {
        if (doing) this.doing = void 0;
        release4();
        this.changed();
      }
    };
    return this.last = this.last.then(run);
  }
};
var push = new Push();
function watchPermission() {
  if (push.impossible) return;
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") push.check();
  });
  navigator.permissions?.query({ name: "notifications" }).then((permission) => permission.addEventListener("change", () => push.check())).catch(() => void 0);
}

// src/notifications.tsx
function NotificationSwitch({ isConnected }) {
  useStore(push);
  y2(() => {
    if (isConnected) push.check();
  }, [isConnected]);
  const { impossible: impossible2, server, doing, problem: problem9 } = push;
  const isOn = !impossible2 && push.isOn;
  const isWaiting = server?.test.type === "waiting";
  const [color, text15] = words2();
  return /* @__PURE__ */ a3("section", { class: box7, "aria-label": texts_default.notification_settings.title.web, children: [
    /* @__PURE__ */ a3(
      "button",
      {
        class: switch3,
        type: "button",
        role: "switch",
        "aria-checked": isOn,
        disabled: !!impossible2 || !!doing || !isConnected,
        onClick: () => isOn ? push.turnOff() : push.turnOn(),
        children: [
          /* @__PURE__ */ a3("span", { children: texts_default.notification_settings.title.web }),
          /* @__PURE__ */ a3("span", { class: track2, "aria-hidden": "true", children: /* @__PURE__ */ a3("span", { class: knob }) })
        ]
      }
    ),
    /* @__PURE__ */ a3("p", { class: `can-select ${text14} ${color}`, role: "status", children: text15 }),
    isOn && doing !== "off" && /* @__PURE__ */ a3("div", { class: test, children: [
      /* @__PURE__ */ a3(
        "button",
        {
          class: `${key} ${button7}`,
          type: "button",
          disabled: !!doing || isWaiting || !isConnected,
          onClick: () => push.testLater(),
          children: texts_default.notification_settings.test_button.web
        }
      ),
      /* @__PURE__ */ a3("p", { class: COLORS.quiet, children: texts_default.notification_settings.about_test.web })
    ] })
  ] });
  function words2() {
    if (impossible2) return [COLORS.quiet, impossible2];
    if (doing === "on") return [COLORS.quiet, texts_default.notification_settings.turning_on.web];
    if (doing === "off") return [COLORS.quiet, texts_default.notification_settings.turning_off.web];
    if (problem9) return [COLORS.bad, problem9];
    if (push.refusal) return [COLORS.bad, push.refusal];
    if (!server) return [COLORS.quiet, texts_default.notification_settings.asking_server.web];
    switch (server.test.type) {
      case "ended":
        return [COLORS.bad, texts_default.notification_settings.ended.web];
      case "failed":
        return [COLORS.bad, server.test.message];
      case "waiting":
        return [COLORS.quiet, texts_default.notification_settings.test_waits.web];
      case "accepted":
        return [
          COLORS.quiet,
          texts_default.notification_settings.test_accepted.web
        ];
      default:
        return [
          COLORS.quiet,
          isOn ? texts_default.notification_settings.is_on.web : texts_default.notification_settings.is_off.web
        ];
    }
  }
}

// src/project-list.module.css
var list8 = "project_list_list";
var project = "project_list_project";
var state8 = "project_list_state";
var needs3 = "project_list_needs";
var path2 = "project_list_path";
var problem8 = "project_list_problem";
var empty3 = "project_list_empty";

// src/project-list.tsx
function ProjectList({ heard, isOld, shown, routeTo: routeTo2, onOpen }) {
  useStore(waiting2);
  const { projects } = heard;
  if (isEmpty(heard)) {
    return /* @__PURE__ */ a3("div", { class: list8, "aria-hidden": "true", children: [
      /* @__PURE__ */ a3(CardShape, {}),
      /* @__PURE__ */ a3(CardShape, {})
    ] });
  }
  if (!projects) return null;
  if (projects.length === 0) {
    return /* @__PURE__ */ a3("p", { class: empty3, children: [
      texts_default.projects.empty.web,
      " ",
      texts_default.projects.how_to_open.web
    ] });
  }
  return /* @__PURE__ */ a3("ul", { class: `${list8} ${isOld ? old : ""}`, children: projects.map((project2) => /* @__PURE__ */ a3("li", { children: /* @__PURE__ */ a3(Card3, { project: project2, isShown: project2.id === shown, to: routeTo2(project2.id), onOpen }) }, project2.id)) });
}
function Card3({ project: project2, isShown, to, onOpen }) {
  const count7 = waiting2.in(project2.id);
  const needs4 = usePulse(waiting2.pulseOf(project2.id));
  const open9 = (event) => {
    event.preventDefault();
    onOpen(to, project2.id);
  };
  return /* @__PURE__ */ a3("a", { class: project, href: addressOf(to), "aria-current": isShown ? "true" : void 0, onClick: open9, children: [
    /* @__PURE__ */ a3("h2", { children: nameOf2(project2) }),
    /* @__PURE__ */ a3("p", { class: `${state8} ${COLORS[STATES[project2.state][0]]}`, children: stateOf(project2) }),
    count7 > 0 && /* @__PURE__ */ a3("p", { ref: needs4, class: `${needs3} ${COLORS.warning}`, children: [
      count7,
      " ",
      needYou(count7)
    ] }),
    /* @__PURE__ */ a3("p", { class: `${path2} ${COLORS.quiet}`, children: project2.path }),
    project2.problem && /* @__PURE__ */ a3("p", { class: `${problem8} ${COLORS.bad}`, children: project2.problem })
  ] });
}

// src/projects-sheet.module.css
var notifications = "projects_sheet_notifications";

// src/projects-sheet.tsx
function ProjectsSheet({ frame: frame2, shown, routeTo: routeTo2, onOpen, onNotPaired }) {
  const [connection, heard] = useLive(null, true, onNotPaired, "sheet");
  const now2 = status(connection, heard);
  const isOld = useLooksOld(now2, true);
  return /* @__PURE__ */ a3(Sheet, { frame: { ...frame2, status: now2 }, icon: "projects", name: texts_default.projects.title.web, children: [
    /* @__PURE__ */ a3(
      ProjectList,
      {
        ...{ heard, isOld, shown, routeTo: routeTo2 },
        onOpen: (route, project2) => {
          onOpen(route, project2);
          if (project2 === shown) frame2.onLeave();
        }
      }
    ),
    /* @__PURE__ */ a3("div", { class: notifications, children: /* @__PURE__ */ a3(NotificationSwitch, { isConnected: connection === "connected" }) })
  ] });
}

// src/tap.ts
var last;
function followTaps() {
  if (!("serviceWorker" in navigator)) return;
  navigator.serviceWorker.addEventListener("message", ({ source, data, ports }) => {
    if (!(source instanceof ServiceWorker)) return;
    const { type: type2, id, target } = Object(data);
    if (type2 !== "tap" || typeof target !== "string") return;
    const release4 = hold();
    if (id !== last) follow5(target);
    last = id;
    ports[0]?.postMessage("heard");
    release4();
  });
  navigator.serviceWorker.startMessages();
}
function follow5(target) {
  const route = inInbox(routeOf(target.slice(target.indexOf("#") + 1)));
  if (route.project === void 0) return;
  lastProject.set(route.project);
  if (!isCopy) return goBeside(route, entriesFromInbox(route));
  history.replaceState(null, "", addressOf(route));
}

// src/touched.ts
var REACTS = 'a, button:enabled, summary, label:has(input:enabled), [role="treeitem"], [role="button"]:not([aria-disabled="true"] *)';
var TEXTS2 = ".can-select, code, input, textarea";
var SLOP3 = 8;
var SHORTEST4 = 90;
var touched;
var isTouch2 = false;
function release3() {
  if (!touched) return;
  const { element, time: time4 } = touched;
  touched = void 0;
  const isOver2 = () => touched?.element !== element && element.removeAttribute("data-touched");
  setTimeout(isOver2, Math.max(0, SHORTEST4 - (performance.now() - time4)));
}
var isText = (event) => event.target instanceof Element && !!event.target.closest(TEXTS2);
function reactToTouches() {
  const passive = { capture: true, passive: true };
  addEventListener("pointerdown", (event) => {
    isTouch2 = event.pointerType !== "mouse";
    if (!event.isPrimary || event.button !== 0 || !(event.target instanceof Element)) return;
    release3();
    const element = event.target.closest(REACTS);
    if (!element) return;
    touched = { element, x: event.clientX, y: event.clientY, time: performance.now() };
    element.setAttribute("data-touched", "");
  }, passive);
  addEventListener("pointermove", (event) => {
    if (!touched || !event.isPrimary) return;
    if (Math.hypot(event.clientX - touched.x, event.clientY - touched.y) > SLOP3) release3();
  }, passive);
  addEventListener("pointerup", release3, passive);
  addEventListener("pointercancel", release3, passive);
  addEventListener("contextmenu", (event) => isTouch2 && !isText(event) && event.preventDefault());
  addEventListener("dragstart", (event) => !isText(event) && event.preventDefault());
}

// src/unreached.module.css
var checks2 = "unreached_checks";
var trying = "unreached_trying";

// src/unreached.tsx
var WAIT = 5e3;
var PATIENCE6 = 5e3;
async function isReached() {
  try {
    const response = await fetch("/manifest.webmanifest", {
      cache: "no-store",
      signal: AbortSignal.timeout(PATIENCE6)
    });
    return ![502, 504].includes(response.status);
  } catch {
    return false;
  }
}
function Unreached() {
  const [isTrying, setIsTrying] = s2(false);
  const tryAgain = async () => {
    setIsTrying(true);
    if (await isReached()) return location.reload();
    setIsTrying(false);
  };
  y2(() => {
    if (isTrying) return;
    const again2 = () => {
      if (document.visibilityState === "visible") void tryAgain();
    };
    const timer4 = setInterval(again2, WAIT);
    document.addEventListener("visibilitychange", again2);
    window.addEventListener("online", again2);
    return () => {
      clearInterval(timer4);
      document.removeEventListener("visibilitychange", again2);
      window.removeEventListener("online", again2);
    };
  }, [isTrying]);
  return /* @__PURE__ */ a3("main", { class: page, children: [
    /* @__PURE__ */ a3("img", { class: logo, src: "/icon-192.png", alt: "", width: "72", height: "72" }),
    /* @__PURE__ */ a3("h1", { children: texts_default.unreached.title.web }),
    /* @__PURE__ */ a3("div", { class: `${box} ${checks2}`, children: [
      /* @__PURE__ */ a3("p", { children: texts_default.unreached.check.web }),
      /* @__PURE__ */ a3("ul", { children: [
        /* @__PURE__ */ a3("li", { children: texts_default.unreached.tailscale.web }),
        /* @__PURE__ */ a3("li", { children: texts_default.unreached.computer.web }),
        /* @__PURE__ */ a3("li", { children: [
          /* @__PURE__ */ a3("code", { children: "choreographer web --tailscale" }),
          " runs on it."
        ] })
      ] })
    ] }),
    /* @__PURE__ */ a3("p", { class: trying, children: texts_default.unreached.tries_again.web }),
    /* @__PURE__ */ a3("button", { class: go, type: "button", "aria-disabled": isTrying, onClick: () => isTrying || tryAgain(), children: isTrying ? texts_default.unreached.trying.web : texts_default.buttons.try_again })
  ] });
}

// src/app.tsx
var PLACES = [
  { name: texts_default.places.inbox.web, Icon: InboxIcon, routeIn: () => ({}) },
  { name: texts_default.places.plan.web, Icon: SIGNS.plan[1], routeIn: (project2, view) => ({ project: project2, view }) },
  { name: texts_default.places.chat.web, Icon: CommentIcon, routeIn: (project2, view) => ({ project: project2, isPlanner: true, view }) },
  { name: texts_default.ideas.title, Icon: SIGNS.idea[1], routeIn: (project2, view, { idea }) => ({ project: project2, isIdeas: true, idea, view }) },
  { name: texts_default.places.files.web, Icon: FolderIcon, routeIn: (project2, view, { files: files4 }) => ({ project: project2, isFiles: true, ...files4, view }) }
];
var placeOf4 = ({ project: project2, isInbox, isPlanner, isIdeas, isFiles }) => project2 === void 0 || isInbox ? 0 : isPlanner ? 2 : isIdeas ? 3 : isFiles ? 4 : 1;
function App() {
  const [paired, setPaired] = s2(isPaired);
  y2(() => {
    if (paired) return push.check();
    forgetAll();
    push.forget();
    waiting2.forget();
    lastProject.forget();
  }, [paired]);
  const route = useRoute();
  useStore(lastProject);
  d2(() => {
    if (paired && route.project !== void 0) lastProject.set(route.project);
  }, [route.project, paired]);
  const current3 = placeOf4(route);
  const project2 = route.project ?? lastProject.id;
  const below2 = A2(() => ({ ...route, projects: void 0 }), [route]);
  const isOpen2 = current3 > 0;
  const isAboveInbox = !isOpen2 && addressOf(below2) !== addressOf({});
  const [arrived, setArrived] = s2({ place: current3, project: project2 });
  const shown = paired ? arrived.project : void 0;
  d2(() => colors.arrive(shown ?? null), [shown]);
  const [ideaCount, setIdeaCount] = s2();
  const [isPlanning, setPlanning] = s2(false);
  const [canFileCover, setFileCover] = s2(true);
  const [views] = useKeptState("views", () => ({}));
  const [allFiles] = useKeptState("files", () => ({}));
  const [allIdeas] = useKeptState("ideas", () => ({}));
  useStore(waiting2);
  const [cards2, decideIn] = useDecided(waiting2.projects ?? [], !isOpen2);
  const [opening, setOpening] = s2();
  const [problem9, setProblem] = s2("");
  const hasOpened = opening !== void 0 && !!waiting2.known?.some((one) => one.project === opening);
  y2(() => {
    if (hasOpened) setOpening(void 0);
  }, [hasOpened]);
  const [sheet2, frame2] = useSheet(route, below2, ["good", ""]);
  if (!paired) return /* @__PURE__ */ a3(Pairing, { onPaired: () => setPaired(true) });
  const onNotPaired = () => setPaired(false);
  const onList = (projects) => {
    if (route.project === void 0 && !projects.some(({ id }) => id === project2)) lastProject.forget();
    if (projects.some(({ id, state: state9 }) => id === opening && state9 === "stopped")) setOpening(void 0);
  };
  const openProject = async (project3) => {
    setProblem("");
    if (waiting2.known?.some((one) => one.project === project3)) return;
    setOpening(project3);
    const failed9 = await carryOut({ type: "open_project", project: project3 }, texts_default.connection.no_answer_try_again.web);
    if (failed9 === void 0) return;
    setProblem(failed9);
    setOpening(void 0);
  };
  const onSwitch = (to, next3) => {
    if (!isOpen2) {
      lastProject.set(next3);
      void openProject(next3);
    }
    if (next3 !== project2) goBeside(to);
  };
  if (route.project !== void 0 && isOpen2) views[route.project] = route.view;
  const view = project2 === void 0 ? void 0 : views[project2];
  if (route.project !== void 0 && route.isFiles) {
    allFiles[route.project] = filesPlaceOf(route);
  }
  if (route.project !== void 0 && route.isIdeas) allIdeas[route.project] = route.idea;
  const idea = project2 === void 0 ? void 0 : allIdeas[project2];
  const files4 = project2 !== void 0 && allFiles[project2] || {};
  const again2 = {
    // From the board or the graph to the list.
    1: { files: files4, idea },
    // From an idea to the list.
    3: idea === void 0 ? void 0 : { files: files4, idea: void 0 },
    // From a file to the tree.
    4: files4.file === void 0 ? void 0 : { files: { folder: parentOf(files4.file) }, idea }
  };
  const sameStopOf = (id) => PLACES[current3].routeIn(id, view, { files: allFiles[id] ?? {}, idea: allIdeas[id] });
  const here2 = project2 === void 0 || !isOpen2 ? {} : PLACES[current3].routeIn(project2, view, { files: files4, idea });
  const own4 = PLACES.map((_3, place9) => place9 === 3 ? idea !== void 0 : place9 === 4 && files4.file !== void 0 && canFileCover);
  const number5 = cards2.filter(waitsForUser).length;
  const stops2 = project2 === void 0 ? [] : PLACES.map(({ name: name8, Icon, routeIn }, place9) => ({
    name: name8,
    Icon,
    route: routeIn(project2, view, { files: files4, idea }),
    again: again2[place9] && routeIn(project2, place9 === 1 ? void 0 : view, again2[place9]),
    count: place9 === 0 ? { number: number5, isCurrent: waiting2.isCurrent, isOld: waiting2.isOld } : place9 === 3 ? ideaCount : void 0,
    pulse: place9 === 0 ? waiting2.pulse : 0,
    isWorking: place9 === 2 && isPlanning
  }));
  return /* @__PURE__ */ a3(
    Places,
    {
      stops: stops2,
      current: current3,
      project: project2,
      onArrive: (place9) => setArrived({ place: place9, project: project2 }),
      own: own4,
      children: [
        /* @__PURE__ */ a3(
          SharedHeader,
          {
            source: arrived.place === 0 ? "inbox" : "project",
            place: here2,
            usageAt: project2 === void 0 ? void 0 : isOpen2 ? here2 : { project: project2, isInbox: true, view },
            isAtPlanner: current3 === 2,
            isAway: own4[current3]
          }
        ),
        /* @__PURE__ */ a3(Place, { isCurrent: !isOpen2, children: /* @__PURE__ */ a3(
          Inbox,
          {
            ...{ cards: cards2, opening, problem: problem9, onList, onNotPaired },
            isShown: arrived.place === 0,
            current: project2,
            viewOf: (id) => views[id]
          }
        ) }),
        project2 !== void 0 && /* @__PURE__ */ a3(
          ProjectPage,
          {
            id: project2,
            isOpen: isOpen2,
            isShown: (arrived.place > 0 || isAboveInbox) && arrived.project === project2,
            route: isOpen2 || isAboveInbox ? below2 : { project: project2, isInbox: true, view },
            isCovered: route.projects === true,
            files: files4,
            idea,
            cards: cards2.filter((card6) => card6.project === project2),
            decide: decideIn(project2),
            onIdeaCount: setIdeaCount,
            onPlanning: setPlanning,
            onCanCover: setFileCover,
            onNotPaired
          },
          project2
        ),
        sheet2?.projects && /* @__PURE__ */ a3(ProjectsSheet, { frame: frame2, shown: project2, routeTo: sameStopOf, onOpen: onSwitch, onNotPaired })
      ]
    }
  );
}
reactToTouches();
colors.arrive(null);
waiting2.remember(knownWaiting());
J(isCopy ? /* @__PURE__ */ a3(Unreached, {}) : /* @__PURE__ */ a3(App, {}), document.body);
followTaps();
if (!isCopy) {
  tidy2.watch();
  watchUser();
  startWorker();
  watchPermission();
}
