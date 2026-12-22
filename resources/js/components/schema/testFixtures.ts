import type { ConditionCatalogue } from './conditions';
import type { SchemaLimits, SchemaNode } from './types';
import type { UnitRatio } from './units';

/** A node with the id as its label, and nothing more than what it is given. */
export function node(id: string, type: SchemaNode['type'], properties: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, edits: 0, label: id, description: null, audience: 'everyone', children: [], ...properties };
}

export const limits: SchemaLimits = {
  nodes: 100,
  section_depth: 3,
  repeated_section_depth: 1,
  inline_options: 10,
  decimals: 3,
  text_length: 100_000,
};

/** Some of the units the server tells. */
export const ratios: UnitRatio[] = [
  { unit: 'mm', dimension: 'length', ratio: 1 },
  { unit: 'cm', dimension: 'length', ratio: 10 },
  { unit: 'm', dimension: 'length', ratio: 1_000 },
  { unit: 'minute', dimension: 'duration', ratio: 1 },
  { unit: 'hour', dimension: 'duration', ratio: 60 },
  { unit: 'month', dimension: 'calendar_duration', ratio: 1 },
];

/** Some of what the server says a condition can be. */
export const catalogue: ConditionCatalogue = {
  fields: [
    { type: 'text', value_type: 'text', operators: ['blank?', 'present?'] },
    { type: 'integer', value_type: 'number', operators: ['=', '!=', '<', '<=', '>', '>=', 'blank?', 'present?'] },
    { type: 'choice', value_type: 'choice', operators: ['=', '!=', 'in', 'not-in', 'blank?', 'present?'] },
  ],
  operators: [
    ...(['=', '!=', '<', '<=', '>', '>='] as const).map((operator) => ({ operator, min_values: 1, max_values: 1 })),
    ...(['in', 'not-in'] as const).map((operator) => ({ operator, min_values: 1, max_values: 10 })),
    ...(['blank?', 'present?'] as const).map((operator) => ({ operator, min_values: 0, max_values: 0 })),
  ],
  max_rules: 10,
};
