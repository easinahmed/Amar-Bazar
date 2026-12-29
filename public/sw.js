// Amar Bazar service worker: web push display + click-through.
// Payload JSON from the server: { title, body, link, picture, tag }.
self.addEventListener('install', function (event) {
  self.skipWaiting();
});

self.addEventListener('activate', function (event) {
  event.waitUntil(self.clients.claim());
});

self.addEventListener('push', function (event) {
  var data = {};
  try {
    data = event.data ? event.data.json() : {};
  } catch (e) {
    data = { title: 'Amar Bazar', body: event.data ? event.data.text() : '' };
  }
  var title = data.title || 'Amar Bazar';
  var options = {
    body: data.body || '',
    tag: data.tag || 'amar-bazar',
    data: { link: data.link || '/' },
  };
  if (data.picture) {
    options.image = data.picture;
  }
  event.waitUntil(self.registration.showNotification(title, options));
});

self.addEventListener('notificationclick', function (event) {
  event.notification.close();
  var link = (event.notification.data && event.notification.data.link) || '/';
  event.waitUntil(
    self.clients.matchAll({ type: 'window', includeUncontrolled: true }).then(function (clients) {
      for (var i = 0; i < clients.length; i++) {
        if ('focus' in clients[i]) {
          clients[i].navigate(link);
          return clients[i].focus();
        }
      }
      return self.clients.openWindow(link);
    })
  );
});
