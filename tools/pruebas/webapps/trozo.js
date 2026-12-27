const p = document.getElementById("x");
function di(t) { if (p) p.textContent = t; console.log("trozo", t, !!p); }
di("hola");
