// SPDX-License-Identifier: AGPL-3.0-or-later
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { hasSimd } from '#lib/simd.js';

// The service worker keeps only the build of what draws PDFs that this browser runs, and is told by its address which.
if (import.meta.env.PROD && 'serviceWorker' in navigator)
	navigator.serviceWorker
		.register(`${import.meta.env.BASE_URL}service-worker.js${hasSimd() ? '' : '?plain'}`)
		.catch(() => {});

export default mount(App, { target: document.getElementById('app')! });
