import java.awt.image.BufferedImage;
import java.awt.image.Raster;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import org.eclipse.imagen.media.cache.CachedTileImpl;
import org.eclipse.imagen.media.cache.ConcurrentTileCacheMultiMap;

public final class CacheCollisionRegression {
    private CacheCollisionRegression() {}

    public static void main(String[] args) {
        CollidingImage first = new CollidingImage(11);
        CollidingImage second = new CollidingImage(29);
        if (first == second || first.hashCode() != second.hashCode()) {
            throw new AssertionError("collision fixture is invalid");
        }

        Raster firstTile = first.getTile(0, 0);
        Raster secondTile = second.getTile(0, 0);
        ConcurrentTileCacheMultiMap cache = new ConcurrentTileCacheMultiMap();
        cache.add(first, 0, 0, firstTile);
        cache.add(second, 0, 0, secondTile);

        if (cache.getTile(first, 0, 0) != firstTile || cache.getTile(second, 0, 0) != secondTile) {
            throw new AssertionError("distinct owners with colliding hash codes share a tile");
        }
        cache.removeTiles(first);
        if (cache.getTile(first, 0, 0) != null || cache.getTile(second, 0, 0) != secondTile) {
            throw new AssertionError("owner-scoped removal crossed an identity boundary");
        }
        verifyConcurrentOwnerIdentity(first);
        System.out.println("IMAGEN_CACHE_COLLISION_REGRESSION=PASS");
    }

    private static void verifyConcurrentOwnerIdentity(CollidingImage owner) {
        int workerCount = 32;
        ExecutorService workers = Executors.newFixedThreadPool(workerCount);
        CountDownLatch ready = new CountDownLatch(workerCount);
        CountDownLatch start = new CountDownLatch(1);
        Set<Object> keys = ConcurrentHashMap.newKeySet();
        for (int worker = 0; worker < workerCount; worker++) {
            workers.execute(
                    () -> {
                        ready.countDown();
                        try {
                            start.await();
                            for (int iteration = 0; iteration < 100; iteration++) {
                                keys.add(CachedTileImpl.hashKey(owner));
                            }
                        } catch (InterruptedException failure) {
                            Thread.currentThread().interrupt();
                            throw new AssertionError(failure);
                        }
                    });
        }
        try {
            if (!ready.await(10, TimeUnit.SECONDS)) {
                throw new AssertionError("owner-key workers did not become ready");
            }
            start.countDown();
            workers.shutdown();
            if (!workers.awaitTermination(10, TimeUnit.SECONDS)) {
                throw new AssertionError("owner-key workers did not terminate");
            }
        } catch (InterruptedException failure) {
            Thread.currentThread().interrupt();
            throw new AssertionError(failure);
        } finally {
            workers.shutdownNow();
        }
        if (keys.size() != 1) {
            throw new AssertionError("concurrent owner identity was not stable");
        }
    }

    private static final class CollidingImage extends BufferedImage {
        private CollidingImage(int sample) {
            super(2, 2, BufferedImage.TYPE_BYTE_GRAY);
            getRaster().setSample(0, 0, 0, sample);
        }

        @Override
        public int hashCode() {
            return 7;
        }
    }
}
