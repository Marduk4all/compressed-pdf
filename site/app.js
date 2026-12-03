(function () {
  var $ = function (id) { return document.getElementById(id); };
  var loupe = $('loupe'), left = $('img-left'), right = $('img-right');
  var crop = 'text', ver = 'standard';
  var de = document.documentElement.lang === 'de';
  var base = de ? '../' : '';
  var sizes = { text: 330, table: 400, stamp: 440, signature: 300, photo: 300 };
  function show() {
    left.src = base + 'images/' + crop + '-' + ver + '.png';
    right.src = base + 'images/' + crop + '-compressed.png';
    left.height = right.height = sizes[crop];
    $('lab-left').textContent = ver === 'original' ? (de ? 'Original · 2,1 MB' : 'Original · 2.1 MB') : 'Standard · 46 KB';
  }
  document.querySelectorAll('[data-crop]').forEach(function (b) {
    b.addEventListener('click', function () {
      crop = b.dataset.crop;
      document.querySelectorAll('[data-crop]').forEach(function (o) { o.setAttribute('aria-pressed', o === b); });
      show();
    });
  });
  document.querySelectorAll('input[name=left]').forEach(function (r) {
    r.addEventListener('change', function () { ver = r.value; show(); });
  });
  $('split').addEventListener('input', function () { loupe.style.setProperty('--x', this.value + '%'); });
  $('spread').addEventListener('input', function () { $('stack').style.setProperty('--s', this.value / 100); });

  var ua = navigator.userAgent, os = /Mac/.test(ua) ? 'mac' : /Windows/.test(ua) ? 'win' : /Linux/.test(ua) ? 'linux' : '';
  var li = os && document.querySelector('#files [data-os=' + os + ']');
  if (li) li.classList.add('mine');

  function openHash() { var d = $(location.hash.slice(1)); if (d && d.tagName === 'DETAILS') d.open = true; }
  window.addEventListener('hashchange', openHash); openHash();

  var more = document.querySelector('.more');
  document.addEventListener('click', function (e) { if (!more.contains(e.target)) more.open = false; });
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape') more.open = false; });
})();
