/* JAI-Ext - OpenSource Java Advanced Image Extensions Library
 * Copyright 2014 GeoSolutions
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.eclipse.imagen.media.cache;

import java.awt.image.DataBuffer;
import java.awt.image.Raster;
import java.awt.image.RenderedImage;
import java.lang.ref.WeakReference;
import java.lang.ref.ReferenceQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import org.eclipse.imagen.CachedTile;
import org.eclipse.imagen.media.cache.ConcurrentTileCache.Actions;

/**
 * Collision-safe replacement for ImageN 0.9.2's cached-tile metadata.
 *
 * <p>The upstream 0.9.2 key packs {@link RenderedImage#hashCode()} and a tile index into a
 * {@code long}. Distinct owners with the same 32-bit hash therefore alias. This replacement keeps
 * the owner weak while using referential equality in both image and tile keys.
 */
public final class CachedTileImpl implements CachedTile {

    private static final long CACHED_TILE_OVERHEAD = 64 + 32 + 96 + 96;

    final Raster tile;
    final WeakReference<RenderedImage> owner;
    final int tileX;
    final int tileY;
    final Object tileCacheMetric;
    private long timeStamp;
    final Object key;
    private final Object imageKey;
    final long tileSize;
    private Actions action;

    public CachedTileImpl(RenderedImage owner, int tileX, int tileY, Raster tile, Object tileCacheMetric) {
        this.owner = new WeakReference<>(owner);
        this.tile = tile;
        this.tileX = tileX;
        this.tileY = tileY;
        this.tileCacheMetric = tileCacheMetric;
        this.key = hashKey(owner, tileX, tileY);
        this.imageKey = hashKey(owner);

        DataBuffer dataBuffer = tile.getDataBuffer();
        this.tileSize = dataBuffer.getDataTypeSize(dataBuffer.getDataType()) / 8L
                * dataBuffer.getSize()
                * dataBuffer.getNumBanks()
                + CACHED_TILE_OVERHEAD;
        updateTileTimeStamp();
    }

    public Object getKey() {
        return key;
    }

    public Object getImageKey() {
        return imageKey;
    }

    public static Object hashKey(RenderedImage owner, int tileX, int tileY) {
        if (owner == null) {
            throw new IllegalArgumentException("Tile owner is required");
        }
        return new TileKey(owner, tileX, tileY);
    }

    public static Object hashKey(RenderedImage owner) {
        if (owner == null) {
            throw new IllegalArgumentException("Tile owner is required");
        }
        return OwnerKey.create(owner);
    }

    public Raster getTile() {
        return tile;
    }

    public RenderedImage getOwner() {
        return owner.get();
    }

    public long getTileTimeStamp() {
        return timeStamp;
    }

    public Object getTileCacheMetric() {
        return tileCacheMetric;
    }

    public long getTileSize() {
        return tileSize;
    }

    public int getAction() {
        return action.valueAction();
    }

    public void setAction(Actions newAction) {
        action = newAction;
    }

    public void updateTileTimeStamp() {
        timeStamp = System.currentTimeMillis();
    }

    private static final class OwnerKey extends WeakReference<RenderedImage>
            implements Comparable<OwnerKey> {
        private static final ReferenceQueue<RenderedImage> STALE_OWNERS = new ReferenceQueue<>();
        private static final ConcurrentHashMap<OwnerKey, Long> OWNER_IDS =
                new ConcurrentHashMap<>();
        private static final AtomicLong NEXT_OWNER_ID = new AtomicLong();

        private final int identityHash;
        private final long ownerId;

        private OwnerKey(RenderedImage owner, ReferenceQueue<RenderedImage> queue, long ownerId) {
            super(owner, queue);
            this.identityHash = System.identityHashCode(owner);
            this.ownerId = ownerId;
        }

        private static OwnerKey create(RenderedImage owner) {
            OwnerKey stale;
            while ((stale = (OwnerKey) STALE_OWNERS.poll()) != null) {
                OWNER_IDS.remove(stale);
            }

            OwnerKey lookup = new OwnerKey(owner, null, 0);
            Long ownerId = OWNER_IDS.get(lookup);
            if (ownerId == null) {
                long candidateId = NEXT_OWNER_ID.incrementAndGet();
                OwnerKey registered = new OwnerKey(owner, STALE_OWNERS, candidateId);
                Long existingId = OWNER_IDS.putIfAbsent(registered, candidateId);
                ownerId = existingId == null ? candidateId : existingId;
            }
            return new OwnerKey(owner, null, ownerId);
        }

        @Override
        public int hashCode() {
            return identityHash;
        }

        @Override
        public boolean equals(Object other) {
            if (this == other) {
                return true;
            }
            if (!(other instanceof OwnerKey that)) {
                return false;
            }
            RenderedImage thisOwner = get();
            RenderedImage thatOwner = that.get();
            if (thisOwner != null && thatOwner != null) {
                return thisOwner == thatOwner;
            }
            return ownerId != 0 && ownerId == that.ownerId;
        }

        @Override
        public int compareTo(OwnerKey other) {
            return Long.compare(ownerId, other.ownerId);
        }
    }

    private static final class TileKey implements Comparable<TileKey> {
        private final OwnerKey owner;
        private final int tileX;
        private final int tileY;
        private final int hash;

        private TileKey(RenderedImage owner, int tileX, int tileY) {
            this.owner = OwnerKey.create(owner);
            this.tileX = tileX;
            this.tileY = tileY;
            int value = 31 * this.owner.hashCode() + tileX;
            this.hash = 31 * value + tileY;
        }

        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public boolean equals(Object other) {
            if (this == other) {
                return true;
            }
            if (!(other instanceof TileKey that)) {
                return false;
            }
            return tileX == that.tileX && tileY == that.tileY && owner.equals(that.owner);
        }

        @Override
        public int compareTo(TileKey other) {
            int ownerOrder = owner.compareTo(other.owner);
            if (ownerOrder != 0) {
                return ownerOrder;
            }
            int xOrder = Integer.compare(tileX, other.tileX);
            return xOrder != 0 ? xOrder : Integer.compare(tileY, other.tileY);
        }
    }
}
