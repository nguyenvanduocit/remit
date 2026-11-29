-- A project's repository says how a chain on it opens it (ADR-0142): a forge remote is opened as a worktree of Remit's
-- clone, a folder path in place. A stored repository was a string, an absolute path for a folder (the Assistant's tools
-- expanded ~/ before storing it) and a remote otherwise; each becomes the policy its string meant. Only a project that
-- still holds a string is written, so a second run changes nothing.
UPDATE projects SET doc = json_set(doc, '$.repos', json((
    SELECT json_group_array(json(p)) FROM (
        SELECT CASE WHEN substr(r.value, 1, 1) = '/'
            THEN json_object('kind', 'in_place', 'path', r.value)
            ELSE json_object('kind', 'worktree', 'remote', r.value) END AS p
        FROM json_each(projects.doc, '$.repos') r ORDER BY r.key))))
WHERE EXISTS (SELECT 1 FROM json_each(projects.doc, '$.repos') r WHERE r.type = 'text');
