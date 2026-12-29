-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Allow Polish as a library language.

ALTER TABLE notenwart.libraries
    DROP CONSTRAINT libraries_language_check,
    ADD CONSTRAINT libraries_language_check CHECK (language IN ('en', 'de', 'pl'));
