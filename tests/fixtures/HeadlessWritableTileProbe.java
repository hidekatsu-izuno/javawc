import java.awt.Point;
import java.awt.image.BufferedImage;
import java.awt.image.TileObserver;
import java.awt.image.WritableRenderedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;

public final class HeadlessWritableTileProbe {
    public static void main(String[] args) throws Exception {
        BufferedImage image = new BufferedImage(2, 3, BufferedImage.TYPE_INT_ARGB);
        WritableRenderedImage writable = image;
        TileObserver observer = (source, x, y, isWritable) -> {
            throw new AssertionError("unexpected notification");
        };
        writable.addTileObserver(observer);
        Point[] points = writable.getWritableTileIndices();
        System.out.println(points[0] + ":" + points[0].x + ":" + points[0].y
                + ":" + (points != writable.getWritableTileIndices())
                + ":" + (points[0] != writable.getWritableTileIndices()[0]));
        System.out.println(writable.isTileWritable(0, 0) + ":" + writable.hasTileWriters()
                + ":" + (writable.getWritableTile(0, 0) == image.getRaster()));
        System.out.println("get:" + (writable.getWritableTile(-1, 3) == image.getRaster()));
        try {
            System.out.println("is:" + writable.isTileWritable(-1, 3));
        } catch (IllegalArgumentException failure) {
            System.out.println("is:" + failure.getClass().getName() + ":" + failure.getMessage());
        }
        writable.releaseWritableTile(-1, 3);
        System.out.println("release:ok");
        writable.releaseWritableTile(0, 0);
        writable.removeTileObserver(observer);

        Point changed = new Point(points[0]);
        changed.setLocation(-1.5, 6.5);
        changed.translate(-2, -4);
        Point independent = changed.getLocation();
        changed.x = 5;
        System.out.println(independent + ":" + independent.getX() + ":" + independent.getY()
                + ":" + independent.equals(new Point(-3, 3)) + ":" + independent.hashCode());
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(buffer)) {
            out.writeObject(independent);
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(buffer.toByteArray()))) {
            System.out.println(buffer.size() + ":" + independent.equals(in.readObject()));
        }

        System.out.println(writable.hasTileWriters() + ":" + (writable.getTile(0, 0) == image.getRaster()));
    }
}
