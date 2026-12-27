¡Claro! Aquí tienes un contador en tres archivos.

**index.html**
```html
<!DOCTYPE html>
<html lang="es">
<head>
  <meta charset="UTF-8">
  <title>Contador &amp; cía</title>
  <link rel="stylesheet" href="style.css">
</head>
<body>
  <h1>Contador</h1>
  <button id="mas">Sumar</button> <span id="n">0</span>
  <p><input id="t" placeholder="Escribe algo"> <b id="eco"></b></p>
  <script src="script.js"></script>
</body>
</html>
```

**style.css**
```css
body { font-family: sans-serif; background: #fef3c7; padding: 12px; }
#n { font-size: 40px; color: #b45309; }
```

**script.js**
```javascript
let n = Number(localStorage.getItem('n') || 0);
const pinta = () => { document.getElementById('n').textContent = n; console.log('contador ' + n); };
document.getElementById('mas').onclick = () => { n++; localStorage.setItem('n', n); pinta(); };
document.getElementById('t').oninput = e => { document.getElementById('eco').textContent = e.target.value.toUpperCase(); console.log('eco ' + e.target.value); };
pinta();
```

Para probarlo:
```bash
python3 -m http.server
```
