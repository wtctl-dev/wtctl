type Point = readonly [x: number, y: number];

export interface Drawing {
	width: number;
	height: number;
	/** The white edge that makes a line pass over the ones below it. */
	halo: number;
	/** One list of control points for each worktree. All have the same length. */
	lines: readonly (readonly Point[])[];
}

/** For wide screens: the lines come from the left and end beside the names of the worktrees. */
export const LYING: Drawing = {
	width: 1440,
	height: 460,
	halo: 10,
	lines: [
		// prettier-ignore
		[[-260, 180], [-80, 180], [80, 180], [250, 170], [420, 50], [620, 0], [700, 120], [560, 300], [330, 440],
			[190, 380], [250, 210], [430, 90], [590, 75], [720, 90], [800, 90], [900, 90], [980, 90], [1060, 90]],
		// prettier-ignore
		[[-260, 230], [-80, 230], [80, 230], [220, 270], [380, 410], [590, 480], [700, 360], [580, 180], [390, 30],
			[220, 20], [190, 140], [320, 270], [490, 265], [640, 230], [780, 230], [900, 230], [980, 230], [1060, 230]],
		// prettier-ignore
		[[-260, 280], [-80, 280], [80, 280], [250, 300], [430, 270], [560, 140], [530, 0], [410, 10], [345, 160],
			[385, 330], [490, 400], [600, 385], [700, 368], [780, 370], [840, 370], [900, 370], [980, 370], [1060, 370]],
	],
};

/** For narrow screens: the lines come from above and end over the names of the worktrees. */
export const UPRIGHT: Drawing = {
	width: 390,
	height: 589,
	halo: 9,
	lines: [
		// prettier-ignore
		[[157, -67], [157, 8], [157, 75], [149, 190], [58, 306], [20, 442], [107, 497], [248, 401], [355, 245],
			[309, 150], [180, 191], [89, 313], [77, 422], [81, 503], [75, 527], [75, 557], [75, 581], [75, 605]],
		// prettier-ignore
		[[195, -67], [195, 8], [195, 75], [225, 170], [332, 279], [385, 422], [299, 497], [157, 415], [43, 286],
			[35, 170], [126, 150], [225, 238], [221, 354], [195, 456], [195, 521], [195, 557], [195, 581], [195, 605]],
		// prettier-ignore
		[[233, -67], [233, 8], [233, 75], [248, 191], [225, 313], [126, 401], [20, 381], [28, 299], [142, 255],
			[271, 282], [324, 354], [313, 429], [305, 497], [315, 521], [315, 539], [315, 557], [315, 581], [315, 605]],
	],
};

export interface Segment {
	line: number;
	path: string;
}

/**
 * The pieces of all lines, in the order in which they are drawn. Each line is a uniform cubic B-spline, so it is
 * smooth where two pieces meet. The lines take turns at being the last one, which is what weaves them.
 */
export function segments({ lines }: Drawing): Segment[] {
	const count = lines[0].length - 3;
	return Array.from({ length: count }, (_, piece) =>
		lines.map((_, turn) => {
			const line = (turn + 2 * piece) % lines.length;
			return { line, path: curve(lines[line], piece) };
		}),
	).flat();
}

/** Where a line ends. The last control points are in a row, so it ends on the last but one. */
export function end({ lines }: Drawing, line: number): Point {
	return lines[line][lines[line].length - 2];
}

function curve(points: readonly Point[], piece: number): string {
	const [before, from, to, after] = points.slice(piece, piece + 4);
	const start = mix([before, 1], [from, 4], [to, 1]);
	const stop = mix([from, 1], [to, 4], [after, 1]);
	return `M${start}C${mix([from, 2], [to, 1])} ${mix([from, 1], [to, 2])} ${stop}`;
}

/** The average of some points by their weights, as it is written in a path. */
function mix(...points: [Point, number][]): string {
	const total = points.reduce((sum, [, weight]) => sum + weight, 0);
	return [0, 1]
		.map((axis) => points.reduce((sum, [point, weight]) => sum + point[axis] * weight, 0) / total)
		.map((value) => value.toFixed(1))
		.join(' ');
}
