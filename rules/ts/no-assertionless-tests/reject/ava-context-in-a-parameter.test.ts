import test from 'ava';
import {attach, open, visit} from './page.js';

export const calledHere = (title, run) => {
	test(title, async t => {
		await run(t);
	});
};
calledHere('a title', t => {
	t.log('nothing');
});

const pageTest = (title: string, run) => {
	test(`${title} in a private factory`, async t => {
		await run(t, await open());
	});
};
export const homeTest = (title: string, run) => {
	pageTest(title, run);
};

export const passesOther = (title: string, run) => {
	test(`${title} without its context`, async () => {
		await run(title);
	});
};

export const forwardedTo = run => {
	test('through a wrapper called here', async t => {
		await run(t);
	});
};
export const forwards = run => {
	forwardedTo(run);
};
forwards(t => {
	t.log('nothing');
});

export const both = (first, second) => {
	test('first', async t => {
		await first(t);
	});
	test('second', async t => {
		await second(t);
	});
};
both(
	t => {
		t.log('nothing');
	},
	async t => {
		t.is(await open(), 'Home');
	},
);

export function overloaded(run: () => void): void;
export function overloaded(run: (t: string) => void): void;
export function overloaded(run) {
	test('overloaded', async t => {
		await run(t);
	});
}
overloaded(visit);

export const usedAsAValue = run => {
	test('used as a value', async t => {
		await run(t);
	});
};
[visit].forEach(usedAsAValue);

export const withoutItsCallback = run => {
	test('called without its callback', async t => {
		await run?.(t);
	});
};
withoutItsCallback();

export const byDefault = (run = visit) => {
	test('callback by default', async t => {
		await run(t);
	});
};

export const replaced = run => {
	run ??= visit;
	test('callback replaced', async t => {
		await run(t);
	});
};

export let factory = run => {
	test('factory replaced', async t => {
		await run(t);
	});
};
factory = visit;

export const attached = run => {
	test('handed to a function from another file', async t => {
		await run(t);
	});
};
export const attaches = run => {
	attach(run, attached);
};

export const leftToImporters = run => {
	test('silent, only other files supply its callback', async t => {
		await run(t);
	});
};
test('empty beside a silent one', t => {
	t.log('nothing');
});

export const inOptions = ({title, run}) => {
	test(title, async t => {
		await run(t);
	});
};

export const twoNames = function again(run, left: number) {
	test('called by its other name', async t => {
		await run(t);
	});
	if (left > 0) {
		again(visit, 0);
	}
};

namespace Pages {
	export const inside = run => {
		test('exported by a namespace', async t => {
			await run(t);
		});
	};
}
Pages.inside(visit);

export const register = () => {
	[visit].forEach(run => {
		test('from an array', async t => {
			await run(t);
		});
	});
};

const eachPage = async (t, run) => {
	await run(t, await open());
};
test('callback without an assertion', async t => {
	await eachPage(t, (context, page) => {
		context.log(page.title);
	});
});
test('callback beside an empty one', async t => {
	await eachPage(t, (context, page) => {
		context.is(page.title, 'Home');
	});
});

export default test(
	'exported as a value',
	async function check(t, run) {
		await run(t);
	},
	visit,
);
