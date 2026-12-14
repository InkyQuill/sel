const { resolve } = require('node:path');

async function createRelease(bundle, fetch = globalThis.fetch) {
  const { main } = require(resolve(bundle));
  process.env['INPUT_TARGET-BRANCH'] = 'main';
  process.env['INPUT_SKIP-GITHUB-PULL-REQUEST'] = 'true';
  const releasesEndpoint = `https://api.github.com/repos/${process.env.GITHUB_REPOSITORY}/releases`;

  // Release Please's prerelease config also marks stable 0.x releases.
  // Set the flag from the candidate's tag before sending the creation request.
  await main((url, options) => {
    if (url === releasesEndpoint && options.method === 'POST') {
      const release = JSON.parse(options.body);
      release.prerelease = release.tag_name.split('+', 1)[0].includes('-');
      options = { ...options, body: JSON.stringify(release) };
    }
    return fetch(url, options);
  });
}

if (require.main === module) {
  createRelease(process.argv[2]).catch(error => {
    console.error(error.message);
    process.exitCode = 1;
  });
}

module.exports = { createRelease };
