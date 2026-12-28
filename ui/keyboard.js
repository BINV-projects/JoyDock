Promise.all([call('settings'), call('lang').then(initLang)]).then(([s]) => {
  document.documentElement.style.setProperty('--acc', s.accent);
  const k = new Keyboard($('#k'), { text: (t) => call('type_text', { text: t }), key: (c) => call('press', { key: c }), close: () => call('close_keyboard') });
  Nav.onButton = (i) => i !== 'dir' && k.button(i); Nav.start();
});
