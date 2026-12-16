let token = null;
const byId = (id) => document.getElementById(id);

function requestStepUpCode(message) {
  const dialog = byId('step-up');
  if (dialog.open) throw new Error('Selesaikan verifikasi yang sedang berlangsung.');
  const input = byId('step-up-code');
  byId('step-up-message').textContent = message;
  dialog.returnValue = '';
  input.value = '';
  return new Promise(resolve => {
    dialog.addEventListener('close', () => {
      const code = dialog.returnValue === 'verify' ? input.value : null;
      input.value = '';
      resolve(code);
    }, { once: true });
    dialog.showModal();
  });
}

async function api(method, path, body, retryStepUp = true) {
  const response = await fetch(path, {
    method,
    headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: 'Bearer ' + token } : {}) },
    body: body ? JSON.stringify(body) : undefined,
    cache: 'no-store',
  });
  const result = await response.json();
  if (response.ok) return result;
  if (result.code === 'STEP_UP_REQUIRED' && retryStepUp) {
    const totp_code = await requestStepUpCode(result.message);
    if (totp_code) {
      await api('POST', '/api/v1/platform/auth/mfa/step-up', { totp_code }, false);
      return api(method, path, body, false);
    }
  }
  throw new Error(result.message || ('HTTP ' + response.status));
}

function bindPlatformLogin(prefix, onLogin) {
  const authBox = byId(prefix + '-auth-box');
  const error = byId(prefix + '-auth-err');
  const credentials = () => ({
    email: byId('platform-email').value,
    password: byId('platform-password').value,
  });
  const output = byId('platform-mfa-output');
  function showError(err) {
    error.textContent = err.message;
    error.classList.remove('hidden');
  }
  function showOutput(value) {
    output.textContent = value;
    output.classList.remove('hidden');
    error.classList.add('hidden');
  }

  byId('platform-login-form').addEventListener('submit', async (event) => {
    event.preventDefault();
    try {
      const mfa_code = byId('platform-mfa-code').value;
      const session = await api('POST', '/api/v1/platform/auth/login', { ...credentials(), mfa_code });
      token = session.token;
      if (session.recovery_required) {
        if (!confirm('Cabut semua sesi dan atur ulang autentikator akun ini?')) {
          await api('POST', '/api/v1/platform/auth/logout');
          token = null;
          return;
        }
        const recovery = await api('POST', '/api/v1/platform/auth/mfa/recover');
        token = null;
        byId('platform-enrollment-code').value = recovery.enrollment_code;
        showOutput('Autentikator lama dicabut. Pilih Siapkan autentikator untuk mendaftarkan perangkat baru.');
        return;
      }
      await onLogin(session);
      event.target.reset();
      output.textContent = '';
      authBox.classList.add('hidden');
      byId(prefix + '-workspace').classList.remove('hidden');
    } catch (err) {
      token = null;
      showError(err);
    }
  });

  byId('platform-mfa-start').addEventListener('click', async () => {
    try {
      const result = await api('POST', '/api/v1/platform/auth/mfa/enroll', {
        ...credentials(), enrollment_code: byId('platform-enrollment-code').value,
      });
      showOutput('Tambahkan akun New System POS di aplikasi autentikator. Pilih kode berbasis waktu dan masukkan kunci berikut: ' + result.secret_base32);
    } catch (err) {
      showError(err);
    }
  });
  byId('platform-mfa-confirm').addEventListener('click', async () => {
    try {
      const result = await api('POST', '/api/v1/platform/auth/mfa/enroll', {
        ...credentials(), enrollment_code: byId('platform-enrollment-code').value,
        totp_code: byId('platform-mfa-code').value,
      });
      byId('platform-enrollment-code').value = '';
      byId('platform-mfa-code').value = '';
      showOutput('Simpan kode pemulihan berikut di tempat aman. Tunggu kode baru dari autentikator untuk masuk.\n\n' + result.recovery_codes.join('\n'));
    } catch (err) {
      showError(err);
    }
  });
  byId('platform-logout').addEventListener('click', async () => {
    try {
      await api('POST', '/api/v1/platform/auth/logout');
      location.reload();
    } catch (err) {
      alert(err.message);
    }
  });
}
