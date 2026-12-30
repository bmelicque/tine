import { appendChild, BoundAttr, ListenerAttr, Reactive, Signal } from "signals";

export { computed$ } from "signals";

export class Option {
	static None() {
		const $ = new this;
		$.$tag = 0;
		return $;
	}

	static Some(_0) {
		const $ = new this;
		$.$tag = 1;
		$._0 = _0;
		return $;
	}

	static fromJson(T, src) { return T.fromJson(src) }

	static fromJsonValue(T, src) { return T.fromJson(src) }

	/**
	 * @template T
	 * @param {T | undefined} value 
	 * @returns {Option<T>}
	 */
	static $wrap(value) {
		return value == null ? Option.None() : Option.Some(value);
	}

	/**
	 * @template T
	 * @param {T | undefined} value 
	 * @returns {Option<T>}
	 */
	$unwrap() {
		return this.$tag === 1 ? this._0 : undefined;
	}

	$clone() {
		const $ = new this;
		$.$tag = this.$tag;
		if (this.$tag) {
			$._0 = this._0.$clone?.() ?? this._0;
		}
		return $;
	}

	isSome() {
		return this.$tag === 1;
	}

	isNone() {
		return this.$tag === 0;
	}

	default(value) {
		return this.$tag === 1 ? this._0 : value;
	}

	map(f) {
		return this.$tag === 1 ? f(this._0) : undefined;
	}
}

/**
 * @template Ok
 * @template Error
 */
export class Result {
	static Ok(_0) {
		const $ = new this;
		$.$tag = 0;
		$._0 = _0;
		return $;
	}

	static Error(_0) {
		const $ = new this;
		$.$tag = 1;
		$._0 = _0;
		return $;
	}

	$clone() {
		const $ = new this;
		$.$tag = this.$tag;
		$._0 = this._0.$clone?.() ?? this._0;
		return $;
	}

	isOk() {
		return this.$tag === 0;
	}

	isError() {
		return this.$tag === 1;
	}

	asOk() {
		return this.$tag === 0 ? this._0 : undefined;
	}

	asError() {
		return this.$tag === 1 ? this._0 : undefined;
	}
}

export function Ok(_0) { return Result.Ok(_0) }
export function Error(_0) { return Result.Error(_0) }

export class Json {
	constructor(data) {
		this.data = data;
	}

	static parse(src) {
		try {
			return Result.Ok(JSON.parse(src));
		} catch (e) {
			return Result.Error(String(e));
		}
	}

	asBool() {
		return typeof this.data === "boolean" ? this.data : undefined;
	}

	asInt() {
		return Number.isInteger(this.data) ? this.data : undefined;
	}

	asFloat() {
		return typeof this.data === "number" ? this.data : undefined;
	}

	asStr() {
		return typeof this.data === "string" ? this.data : undefined;
	}

	asArray() {
		return Array.isArray(this.data) ? this.data : undefined;
	}

	asObject() {
		const isObject = typeof this.data == "object" && this.data !== null && !Array.isArray(this.data);
		return isObject ? this.data : undefined;
	}

	get(field) {
		return this.data.hasOwnProperty(field) ? this.data[field] : undefined;
	}
}

export function parse(src) { return Json.parse(src) }

export function asBool(data) {
	return typeof data === "boolean" ? data : undefined;
}

export function asInt(data) {
	return Number.isInteger(data) ? data : undefined;
}

export function asFloat(data) {
	return typeof data === "number" ? data : undefined;
}

export function asStr(data) {
	return typeof data === "string" ? data : undefined;
}

export function asArray(data) {
	return Array.isArray(data) ? data : undefined;
}

export function asObject(data) {
	const isObject = typeof data == "object" && data !== null && !Array.isArray(data);
	return isObject ? data : undefined;
}

/**
 * Get the cloned value of given item.
 * @template T
 * @param {T} x 
 * @returns {T}
 */
export function clone(x) {
	if (typeof x !== "object" || !x) return x;

	if (Array.isArray(x)) return cloneArray(x);

	return x.$clone?.() ?? x
}

/**
 * Clone the given array.
 * @template T
 * @param {T[]} a
 * @returns {T[]}
 */
export function cloneArray(a) {
	const len = a.length;
	const out = new Array(len);
	for (let i = 0; i < len; i++) {
		const v = a[i];
		out[i] = typeof v === "object" && v ? get(v) : v;
	}
	return out;
}

/***************************
 *	WRAPPERS FOR JS TYPES  *
 ***************************/

export class Bool extends Boolean {
	static fromJson(T, src) {
		try {
			return this.fromJsonValue(T, JSON.parse(src));
		} catch (e) {
			return Result.Error(String(e));
		}
	}

	static fromJsonValue(T, src) {
		return typeof src === "boolean" ? Result.Ok(src) : Result.Error("expected a bool");
	}
}

export class Int extends Number {
	static fromJson(T, src) {
		try {
			return this.fromJsonValue(T, JSON.parse(src));
		} catch (e) {
			return Result.Error(String(e));
		}
	}

	static fromJsonValue(T, src) {
		return typeof src === "number" && Number.isInteger(src) ? Result.Ok(src) : Result.Error("expected an integer");
	}
}

export class Float extends Number {
	static fromJson(T, src) {
		try {
			return this.fromJsonValue(T, JSON.parse(src));
		} catch (e) {
			return Result.Error(String(e));
		}
	}

	static fromJsonValue(T, src) {
		return typeof src === "number" ? Result.Ok(src) : Result.Error("expected a float");
	}
}

export class Str extends String {
	static fromJson(T, src) {
		try {
			return this.fromJsonValue(T, JSON.parse(src));
		} catch (e) {
			return Result.Error(String(e));
		}
	}

	static fromJsonValue(T, src) {
		return typeof src === "string" ? Result.Ok(src) : Result.Error("expected a string");
	}
}

export class _Array extends Array {
	static fromJson(T, src) {
		try {
			return _Array.fromJsonValue(T, JSON.parse(src));
		} catch (e) {
			return Result.Error(String(e));
		}
	}

	static fromJsonValue(T, src) {
		if (!Array.isArray(src)) return Result.Error("expected an array");
		const array = [];
		for (const e of src) {
			const result = T.fromJson(e);
			if (result.$tag !== 0) return Result.Error(result._0);
			array.push(result._0);
		}
		return Result.Ok(array);
	}

	len() { return this.length }

	get(index) { return this[index] }

	set(index, value) {
		const isInBounds = index > 0 && index < this.length && isInteger(index);
		if (isInBounds) this[index] = value;
		return isInBounds;
	}
}

export function setArrayAt(array, index, value) {
	const isInBounds = index > 0 && index < array.length && isInteger(index);
	if (isInBounds) array[index] = value;
	return isInBounds;
}

/***********************
 *	DOM MANIPULATIONS  *
 ***********************/

/**
 * Create a DOM Element, possibly reactive depending on the params used at creation.
 *
 * Children (inner nodes) can be created from:
 * - primitive values (`string`, `number`, etc.), that will be converted to Text nodes
 * - regular DOM nodes or elements
 * - reactive values (Signals or Listeners), that will be converted to reactive nodes
 * - any kind of expression evaluates to one of the above
 */
export function createElement(tag, attributes, children) {
	const element = document.createElement(tag);
	for (const [key, value] of Object.entries(attributes)) {
		if (key.startsWith("on")) element.addEventListener(key.slice(2), value);
		else if (value instanceof Reactive) {
			const isBound = (key === "value" || key === "checked" || key === "open") && value instanceof Signal;
			if (isBound) new BoundAttr(value, element, key);
			else new ListenerAttr(value, element, key);
		}
		else if (typeof value === "boolean") element[key] = value;
		else element.setAttribute(key, value ?? "");
	}
	if (children) for (const child of children) appendChild(element, child);

	return element;
}

/**
 * Generic combiner, based on MurmurHash3's block mixing.
 * Has good entropy on lower bits.
 * @param {number} h 
 * @param {number} k 
 * @returns {number}
 */
export function hashCombine(h, k) {
	k = Math.imul(k, 0xcc9e2d51);
	k = (k << 15) | (k >>> 17);
	k = Math.imul(k, 0x1b873593);
	h ^= k;
	h = (h << 13) | (h >>> 19);
	h = (Math.imul(h, 5) + 0xe6546b64) | 0;
	return h;
}

export function hashFinalize(h) {
	h ^= h >>> 16;
	h = Math.imul(h, 0x85ebca6b);
	h ^= h >>> 13;
	h = Math.imul(h, 0xc2b2ae35);
	h ^= h >>> 16;
	return h;
}

export function hashBool(value) {
	return value ? 1 : 0;
}

export function hashInt(value) {
	return value | 0
}

// Handling floats: use TypedArrays to handle a f64 as two i32.
let floatBuffer, intView;
export function hashFloat(n) {
	if (floatBuffer === undefined) {
		floatBuffer = new Float64Array(1);
		intView = new Int32Array(floatBuffer.buffer);
	}
	floatBuffer[0] = n;
	return hashCombine(intView[0], intView[1]);
}

// Strings : FNV-1a
export function hashString(s) {
	let h = 0x811c9dc5 | 0;
	for (let i = 0; i < s.length; i++) {
		h ^= s.charCodeAt(i);
		h = Math.imul(h, 0x01000193);
	}
	return h;
}

export function hashAny(v) {
	if (v === null || v === undefined) return 0x9747b28c;
	const t = typeof v;
	if (t === "number") return hashFloat(v);
	if (t === "string") return hashString(v);
	if (t === "boolean") return hashBool(v);
	if (Array.isArray(v)) {
		let h = arr.length;
		for (let i = 0; i < arr.length; i++) {
			h = hashCombine(h, hashAny(arr[i]));
		}
		return h;
	};
	return v.hash();
}

/**
 * Handle equality checks for equatable arrays and tuples.
 * Equatable arrays are arrays of primitives and other equatable arrays.
 * @param {*} a 
 * @param {*} b 
 */
export function eqArray(a, b) {
	if (a.length !== b.length) return false;
	for (let i = 0; i < a.length; i++)
		if (!Array.isArray(a[i]) && a[i] !== b[i] || !eqArray(a[i], b[i]))
			return false;
	return true;
}

export function eqAny(a, b) {
	if (a === b) return true;
	let ta = typeof a, tb = typeof b;
	if (ta !== tb || ta !== "object") return false;
	if (a.constructor !== b.constructor) return false;
	if (Array.isArray(a)) {
		if (a.length !== b.length) return false;
		for (let i = 0; i < a.length; i++)
			if (!eqAny(a[i], b[i])) return false;
		return true;
	}
	if ("eq" in a) return a.eq(b);
	return false;
}

const EMPTY = 0;
const OCCUPIED = 1;
const DELETED = 2; // tombstone

export class Map {
	constructor(capacity = 16) {
		this._resize(capacity);
	}

	static new() {
		return new Map();
	}

	/**
	 * Resize the whole map (also clears it)
	 * @param {number} capacity should be a power of two
	 */
	_resize(capacity) {
		this.capacity = capacity; // should always be a power of 2
		this.mask = capacity - 1;
		this.state = new Uint8Array(capacity);
		this.keys = new Array(capacity);
		this.values = new Array(capacity);
		this.count = 0; // truly occupied slots
		this.tombstones = 0; // deleted slots
	}

	/**
	 * Probe the map to find if the key was already inserted
	 * @param {unknown} key
	 * @returns {number} positive if found, else negative = `-(insertPoint + 1)`
	 */
	_probe(key) {
		const h = hashAny(key) >>> 0;
		let idx = h & this.mask;
		let firstTombstone = -1;

		for (let i = 0; i < this.capacity; i++) {
			const s = this.state[idx];

			switch (s) {
				case EMPTY:
					// Not found, returning either this or the first found tombstone
					const i = firstTombstone !== -1 ? firstTombstone : idx;
					return -(i + 1);
				case DELETED:
					if (firstTombstone === -1) firstTombstone = idx;
					break;
				case OCCUPIED:
					if (eqAny(this.keys[idx], key)) return idx;
					break;
			}

			idx = (idx + 1) & this.mask; // linear probing; `& mask` = wraparound
		}

		throw new Error("hash table full");
	}

	get(key) {
		const r = this._probe(key);
		return r >= 0 ? Option.Some(this.values[r]) : Option.None();
	}

	insert(key, value) {
		this._maybeGrow();
		let r = this._probe(key);
		let existed = r >= 0;
		if (r < 0) {
			r = -(r + 1);
			if (this.state[r] === DELETED) this.tombstones--;
			this.state[r] = OCCUPIED;
			this.keys[r] = key;
			this.count++;
		}
		this.values[r.idx] = value;
		return existed;
	}

	remove(key) {
		const r = this._probe(key);
		if (r < 0) return Option.None();
		const result = this.values[r];
		this.state[r] = DELETED;
		// release the key and value
		this.keys[r] = undefined;
		this.values[r] = undefined;
		this.count--;
		this.tombstones++;
		return Option.Some(result);
	}

	// Grow if occupied+tombstones is more than ~70% of capacity.
	// Tombstones are counted, or else table with lots of deletes/sets would
	// never rehash and probe chains would grow indefinitely.
	_maybeGrow() {
		if ((this.count + this.tombstones + 1) / this.capacity <= 0.7) return;

		const oldKeys = this.keys,
			oldValues = this.values,
			oldState = this.state,
			oldCapacity = this.capacity;
		// double only if more occupied than tombstones (else a compaction will
		// be better)
		const shouldDouble = this.count / oldCapacity > 0.35;
		this._resize(shouldDouble ? oldCapacity * 2 : oldCapacity);

		for (let i = 0; i < oldCapacity; i++) {
			if (oldState[i] === OCCUPIED) {
				this._insertRehashed(oldKeys[i], oldValues[i]);
			}
		}
	}

	_insertRehashed(key, value) {
		const h = hashAny(key) >>> 0;
		let idx = h & this.mask;

		while (this.state[idx] === OCCUPIED) {
			idx = (idx + 1) & this.mask;
		}

		this.state[idx] = OCCUPIED;
		this.keys[idx] = key;
		this.values[idx] = value;
		this.count++;
	}
}

/**
 * A thin wrapper around a regular object that implements the same methods as
 * `Map`.
 * 
 * This serves as a light-weight alternative for it when the key type can be
 * proven to be primitive.
 */
export class LightMap {
	constructor() {
		this.data = Object.create(null);
	}

	static new() {
		return new LightMap();
	}

	get(key) {
		return Option.$from(this.data[key]);
	}

	insert(key, value) {
		const result = this.get(key);
		this.data[key] = value;
		return result;
	}

	remove(key) {
		const result = this.get(key);
		delete this.data[key];
		return result;
	}
}

/**
 * Convert a `LightMap` to a regular `Map`
 * @param {LightMap} lightMap The `LightMap` to transform
 * @returns {Map} The transformed map
 */
export function lightMapToMap(lightMap) {
	const size = Object.keys(lightMap).length;
	let capacity = 1;
	if ((size & (size - 1) === 0)) capacity = size;
	else while (capacity < size) capacity <<= 1;
	if ((size / capacity) > 0.7) capacity <<= 1;
	const map = new Map(capacity);
	for (const key in lightMap) map.insert(key, lightMap[key]);
	return map;
}