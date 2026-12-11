import java.awt.Point;
import java.awt.geom.Point2D;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;

public final class HeadlessPointProbe {
    private static final class TaggedPoint extends Point {
        int moves;

        @Override
        public void move(int x, int y) {
            moves++;
            super.move(x + 1, y - 1);
        }
    }

    private static final class CheckedPoint extends Point2D.Double {
        int reads;

        CheckedPoint(double x, double y) {
            super(x, y);
        }

        @Override
        public double getY() {
            reads++;
            return y;
        }
    }

    public static void main(String[] args) throws Exception {
        Point2D.Double precise = new Point2D.Double(1.5, -0.0);
        Point2D.Float single = new Point2D.Float(1.5f, 0.0f);
        System.out.println(precise + ":" + single + ":" + precise.equals(single));
        System.out.println(precise.hashCode() + ":" + single.hashCode());
        single.x = 3.0f;
        precise.y = 4.0;
        single.setLocation(1.0f, 2.0f);
        System.out.println(single.distance(4, 6) + ":" + single.distanceSq(4, 6)
                + ":" + single.distance(new Point(4, 6)) + ":" + single.distanceSq(new Point(4, 6)));
        System.out.println(Point2D.distance(1, 2, 4, 6) + ":" + Point2D.distanceSq(1, 2, 4, 6));
        Point2D copied = new Point2D.Float();
        copied.setLocation(precise);
        System.out.println(copied + ":" + copied.distance(precise));
        copied.setLocation(Double.NaN, Double.POSITIVE_INFINITY);
        System.out.println(copied + ":" + copied.equals(copied) + ":" + copied.distance(precise));

        TaggedPoint tagged = new TaggedPoint();
        tagged.setLocation(new Point(3, 4));
        tagged.setLocation(1, 2);
        TaggedPoint snapshot = (TaggedPoint) tagged.clone();
        tagged.translate(1, 1);
        System.out.println(tagged + ":" + tagged.moves + ":" + snapshot + ":" + snapshot.moves);
        CheckedPoint checked = new CheckedPoint(5.0, 7.0);
        System.out.println(checked.equals(new Point(2, 7)) + ":" + checked.reads);
        System.out.println(checked.equals(new Point(5, 7)) + ":" + checked.reads);

        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(buffer)) {
            out.writeObject(precise);
            out.writeObject(single);
            out.writeObject(precise);
        }
        int checksum = 0;
        for (byte value : buffer.toByteArray()) checksum = 31 * checksum + (value & 255);
        System.out.println(buffer.size() + ":" + checksum
                + ":" + ObjectStreamClass.lookup(Point2D.Double.class).getSerialVersionUID()
                + ":" + ObjectStreamClass.lookup(Point2D.Float.class).getSerialVersionUID());
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(buffer.toByteArray()))) {
            Object first = in.readObject();
            Object second = in.readObject();
            System.out.println(first + ":" + second + ":" + (first == in.readObject()));
        }
        nullFailure(() -> new Point((Point) null));
        nullFailure(() -> tagged.setLocation((Point) null));
        nullFailure(() -> copied.setLocation((Point2D) null));
        nullFailure(() -> copied.distance((Point2D) null));
        nullFailure(() -> copied.distanceSq((Point2D) null));
    }

    private static void nullFailure(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("expected NullPointerException");
        } catch (NullPointerException failure) {
            System.out.println(failure.getMessage());
        }
    }
}
