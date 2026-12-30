// SPDX-License-Identifier: AGPL-3.0-or-later
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

if (import.meta.env.PROD && 'serviceWorker' in navigator)
	navigator.serviceWorker.register(`${import.meta.env.BASE_URL}service-worker.js`).catch(() => {});

export default mount(App, { target: document.getElementById('app')! });
