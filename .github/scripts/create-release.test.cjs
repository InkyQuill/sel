const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { test } = require('node:test');
const { createRelease } = require('./create-release.cjs');

const config = fs.readFileSync('release-please-config.json', 'utf8');
const cargo = fs.readFileSync('Cargo.toml', 'utf8');
const repo = 'example/sel';
const sha = 'a'.repeat(40);

for (const suffix of ['', '-rc.1', '-alpha.1', '-beta.2']) {
  const version = `0.3.0${suffix}`;
  test(`create v${version} with the correct GitHub Release status`, async t => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sel-release-'));
    t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
    const output = path.join(dir, 'output');
    fs.writeFileSync(output, '');
    process.env.GITHUB_OUTPUT = output;
    process.env.GITHUB_REPOSITORY = repo;
    process.env.INPUT_TOKEN = 'fake-token';

    const files = {
      'release-please-config.json': config,
      '.release-please-manifest.json': JSON.stringify({ '.': version }),
      'Cargo.toml': cargo.replace(/^version = ".*"$/m, `version = "${version}"`),
    };
    const releases = [];
    const pullRequest = {
      number: 12,
      title: `chore(main): release ${version}`,
      body: `Release Please\n---\n\n## ${version}\n\n* Release notes\n\n---\nGenerated release PR`,
      base: { ref: 'main' },
      head: { ref: 'release-please--branches--main--components--sel-rs' },
      merge_commit_sha: sha,
      merged_at: '2026-01-01T00:00:00Z',
      labels: [{ name: 'autorelease: pending' }, { name: 'keep' }],
    };

    const fakeGitHub = async (url, options) => {
      const { origin, pathname } = new URL(url);
      assert.equal(origin, 'https://api.github.com');
      const route = `${options.method} ${pathname}`;
      switch (route) {
        case `GET /repos/${repo}/git/trees/main`:
          return Response.json({
            tree: Object.keys(files).map(filename => ({ path: filename, type: 'blob', sha: filename })),
            truncated: false,
          });
        case `GET /repos/${repo}/git/blobs/release-please-config.json`:
        case `GET /repos/${repo}/git/blobs/.release-please-manifest.json`:
        case `GET /repos/${repo}/git/blobs/Cargo.toml`:
          return Response.json({
            content: Buffer.from(files[pathname.split('/').at(-1)]).toString('base64'),
            encoding: 'base64',
          });
        case `GET /repos/${repo}/pulls`:
          return Response.json([pullRequest]);
        case `POST /repos/${repo}/releases`: {
          const release = JSON.parse(options.body);
          releases.push(release);
          return Response.json({
            ...release,
            id: 1,
            html_url: `https://github.com/${repo}/releases/tag/${release.tag_name}`,
          }, { status: 201 });
        }
        case `POST /repos/${repo}/issues/12/comments`:
          return Response.json({});
        case `POST /repos/${repo}/issues/12/labels`:
          for (const name of JSON.parse(options.body).labels) {
            if (!pullRequest.labels.some(label => label.name === name)) {
              pullRequest.labels.push({ name });
            }
          }
          return Response.json({});
        case `DELETE /repos/${repo}/issues/12/labels/autorelease%3A%20pending`:
          pullRequest.labels = pullRequest.labels.filter(label => label.name !== 'autorelease: pending');
          return Response.json({});
        default:
          assert.fail(`Unexpected GitHub request: ${route}`);
      }
    };

    await createRelease(process.env.RELEASE_PLEASE_ACTION, fakeGitHub);
    assert.equal(releases.length, 1);
    assert.equal(releases[0].tag_name, `v${version}`);
    assert.equal(releases[0].target_commitish, sha);
    assert.equal(releases[0].draft, false);
    assert.equal(releases[0].prerelease, Boolean(suffix));
    const outputs = fs.readFileSync(output, 'utf8');
    assert.match(outputs, /release_created<<[^\n]+\ntrue\n/);
    assert.ok(outputs.includes(`\nv${version}\n`));
    assert.ok(outputs.includes(`\n${sha}\n`));

    fs.writeFileSync(output, '');
    await createRelease(process.env.RELEASE_PLEASE_ACTION, fakeGitHub);
    assert.equal(releases.length, 1);
    assert.doesNotMatch(fs.readFileSync(output, 'utf8'), /release_created<</);
    assert.deepEqual(pullRequest.labels.map(label => label.name).sort(), ['autorelease: tagged', 'keep']);
  });
}
