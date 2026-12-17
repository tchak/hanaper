import { useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Menu, MenuItem, MenuSection } from '../Menu';
import { nodeTypeGroups, offered } from './nodeTypes';
import { useSchemaEditor } from './SchemaEditorContext';
import { fits, type Place } from './types';

interface Props {
  /** The button that opens the menu. */
  trigger: ReactNode;
  /** Where the node would go, which says what it can be. */
  place: Place;
  parent: string;
  after: string | null;
}

/** A button that adds a node at a place, of a type picked from its menu. */
export function AddNodeMenu({ trigger, ...where }: Props) {
  return (
    <Menu trigger={trigger}>
      <TypesToAdd {...where} />
    </Menu>
  );
}

/** Every card has such a menu, whose items are left until it is open. */
function TypesToAdd({ place, parent, after }: Omit<Props, 'trigger'>) {
  const { t } = useLingui();
  const { limits, add } = useSchemaEditor();

  const groups = nodeTypeGroups
    .map((group) => ({ ...group, types: group.types.filter((type) => fits(type, place, limits)) }))
    .filter((group) => group.types.length > 0);

  return groups.map((group) => (
    <MenuSection key={group.types[0]} title={t(group.title)}>
      {group.types.map((type) => {
        const { icon: Icon, name } = offered(type);

        return (
          <MenuItem key={type} textValue={t(name)} onAction={() => add(type, place, parent, after)}>
            <span className="flex items-center gap-2">
              <Icon className="size-4 text-fg-muted" />
              {t(name)}
            </span>
          </MenuItem>
        );
      })}
    </MenuSection>
  ));
}
