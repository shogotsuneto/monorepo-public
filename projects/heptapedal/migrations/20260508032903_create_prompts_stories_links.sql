-- Languages registry, shared by both prompts and stories.
CREATE TABLE languages (
    code  TEXT PRIMARY KEY,  -- 'ja', 'en', 'zh', ...
    label TEXT NOT NULL      -- '日本語', 'English', '中文', ...
);

INSERT INTO languages (code, label) VALUES
    ('ja', '日本語'),
    ('en', 'English'),
    ('zh', '中文'),
    ('ko', '한국어'),
    ('fr', 'Français'),
    ('de', 'Deutsch');

-- A prompt: a question or speaking-test instruction the user might be
-- asked to respond to. Stand-alone — a prompt can exist without any
-- stories linked to it (capturing a question you anticipate before
-- you've prepared an answer).
CREATE TABLE prompts (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    text       TEXT        NOT NULL,
    language   TEXT        NOT NULL DEFAULT 'en' REFERENCES languages(code),
    tags       TEXT[]      NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A story: a single *telling* of a prepared answer / anecdote. The same
-- underlying experience told two ways (1-min vs 2-min, formal vs
-- casual) is stored as two separate rows — the schema imposes no
-- canonical "anecdote" identity, leaving variants to live as their own
-- rows that can both link to the same prompts.
CREATE TABLE stories (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    text       TEXT        NOT NULL,
    language   TEXT        NOT NULL DEFAULT 'en' REFERENCES languages(code),
    tags       TEXT[]      NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Many-to-many: which stories can answer which prompts. One story can
-- be linked to many prompts ("Australia trip" fits "memorable
-- experience" / "cultural challenge" / "what shaped you"); one prompt
-- can have many candidate stories (variants).
--
-- `language` is intentionally NOT a column here — cross-language
-- linking is allowed (e.g. an English prompt with a Japanese first
-- draft of the story).
CREATE TABLE prompt_story_links (
    prompt_id  UUID        NOT NULL REFERENCES prompts(id)  ON DELETE CASCADE,
    story_id   UUID        NOT NULL REFERENCES stories(id)  ON DELETE CASCADE,
    notes      TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (prompt_id, story_id)
);

-- Shared `updated_at` trigger function — reused by both prompts and
-- stories so new entity tables can pick up the same behaviour without
-- redefining the function.
CREATE OR REPLACE FUNCTION update_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER prompts_updated_at
    BEFORE UPDATE ON prompts
    FOR EACH ROW EXECUTE FUNCTION update_updated_at();

CREATE TRIGGER stories_updated_at
    BEFORE UPDATE ON stories
    FOR EACH ROW EXECUTE FUNCTION update_updated_at();
