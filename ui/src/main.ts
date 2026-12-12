import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';

const host = document.getElementById('app');
if (host) {
  mount(App, { target: host });
}
