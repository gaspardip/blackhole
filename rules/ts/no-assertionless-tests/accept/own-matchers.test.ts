import {expect, test} from 'vitest';
import {compile} from './compile';
import {logger, save} from './save';

test('warns about an option it does not know', () => {
  compile('<p>', {unknown: true});
  expect('unknown option').toHaveBeenWarned();
  expect('unknown option').toHaveBeenWarnedTimes(1);
  expect('unknown option').withContext('compile').toHaveBeenWarned();
  expect('missing end tag').not.toHaveBeenWarned();
  expect.soft(`unknown option`).toHaveBeenWarnedLast();
});

test('stores the order as it was given', () => {
  const order = {id: 1};
  save(order);
  expect(order).toMatchStored(order);
  expect('order 1').toBeIn('outbox');
});

test('hands the logger to itself', () => {
  save({id: 2});
  expect(logger).toHaveBeenCalledWith(logger);
});
