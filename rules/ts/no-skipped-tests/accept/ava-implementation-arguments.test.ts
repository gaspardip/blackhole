import test from 'ava';
import {render} from './render.js';

test('renders an open item', (t, item: {todo: boolean; text: string}) => {
	t.is(render(item), '[ ] write');
}, {todo: true, text: 'write'});
