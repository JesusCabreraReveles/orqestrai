import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import AuthGate from './components/AuthGate.svelte';
import { loadOwner } from './owner.svelte';
import { loadAuthStatus, installAuthInterceptor } from './auth.svelte';

// El tema se aplica antes de montar nada, para que la pantalla de acceso también lo respete.
try {
  const saved = localStorage.getItem('orqestrai_theme');
  document.documentElement.className = saved || 'theme-deep';
} catch {
  document.documentElement.className = 'theme-deep';
}

installAuthInterceptor();

const target = document.getElementById('app')!;

loadAuthStatus().then(status => {
  const gate =
    status &&
    (status.setup_required || !status.authenticated || Boolean(status.user?.must_change_password));
  if (status && gate) {
    mount(AuthGate, { target, props: { status } });
  } else {
    loadOwner();
    mount(App, { target });
  }
});
