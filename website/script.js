// Copy buttons next to the install commands.
for (const button of document.querySelectorAll('.copy')) {
  button.addEventListener('click', async () => {
    const code = button.parentElement.querySelector('code');
    try {
      await navigator.clipboard.writeText(code.textContent);
      button.textContent = 'Copied';
    } catch {
      // No clipboard access: select the command so it can be copied by hand.
      getSelection().selectAllChildren(code);
      button.textContent = 'Selected';
    }
    setTimeout(() => { button.textContent = 'Copy'; }, 1500);
  });
}

// Theme preview.
const shot = document.getElementById('theme-shot');
const themeButtons = document.querySelectorAll('[data-theme]');
for (const button of themeButtons) {
  button.addEventListener('click', () => {
    const name = button.dataset.theme;
    shot.src = `assets/themes/${name}.png`;
    shot.alt = `vtop2 with the ${name} theme`;
    for (const other of themeButtons) {
      other.setAttribute('aria-pressed', String(other === button));
    }
  });
}
