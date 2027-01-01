// Figure "break" of templates/components/chain.html: one button per fault.
// Without this script the page shows all cases as a list.
(function () {
  document.querySelectorAll('[data-chain-break]').forEach(function (fig) {
    var cases = Array.prototype.slice.call(fig.querySelectorAll('.chn__list section'));
    var bar = document.createElement('div');
    bar.className = 'chn__pick';
    bar.setAttribute('role', 'group');
    bar.setAttribute('aria-label', 'Pick a fault');
    var list = fig.querySelector('.chn__list');
    list.setAttribute('aria-live', 'polite');
    var buttons = cases.map(function (c, i) {
      var b = document.createElement('button');
      b.type = 'button';
      b.textContent = c.querySelector('h4').textContent;
      b.addEventListener('click', function () { show(i); });
      bar.appendChild(b);
      return b;
    });
    function show(n) {
      cases.forEach(function (c, i) {
        c.hidden = i !== n;
        buttons[i].setAttribute('aria-pressed', String(i === n));
      });
    }
    fig.insertBefore(bar, list);
    show(0);
  });
})();
