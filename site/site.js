const digits = document.querySelector('#digits');
const play = document.querySelector('#play');
const reset = document.querySelector('#reset');
let remaining = 10000;
let deadline;
let wake;

function paint(seconds) {
  digits.textContent = (seconds < 0 ? '+' : '') + '00:' + String(Math.abs(seconds)).padStart(2, '0');
  digits.parentElement.className = 'screen' + (seconds <= 0 ? ' over' : seconds <= 5 ? ' warning' : '');
}

function tick() {
  remaining = Math.max(-5000, deadline - performance.now());
  const seconds = Math.ceil(remaining / 1000);
  paint(seconds);
  if (seconds === -5) {
    wake = undefined;
    play.textContent = 'Replay demo';
    return;
  }
  wake = setTimeout(tick, remaining - (seconds - 1) * 1000);
}

play.onclick = () => {
  if (wake !== undefined) {
    clearTimeout(wake);
    wake = undefined;
    remaining = deadline - performance.now();
    play.textContent = 'Resume';
    return;
  }
  if (remaining <= -5000) remaining = 10000;
  deadline = performance.now() + remaining;
  play.textContent = 'Pause';
  tick();
};
reset.onclick = () => {
  clearTimeout(wake);
  wake = undefined;
  remaining = 10000;
  play.textContent = 'Start demo';
  paint(10);
};

// Browsers can report Intel on Apple Silicon. Keep both Mac choices visible.
const platform = navigator.userAgentData?.platform || navigator.platform || '';
const packages = document.querySelector('#packages');
if (packages.querySelector('.package')) {
  if (/^Win/.test(platform)) {
    document.querySelector('#cta').textContent = 'Download for Windows';
    const link = packages.querySelector('#windows-x64');
    link.classList.add('recommended');
    document.querySelector('.intro a').href = link.href;
  } else if (/^Mac/.test(platform) && navigator.maxTouchPoints < 2) {
    document.querySelector('#cta').textContent = 'Choose your Mac download';
    packages.querySelector('#windows-x64').before(packages.querySelector('#macos-arm64'), packages.querySelector('#macos-x64'));
  }
}
