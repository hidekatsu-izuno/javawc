import java.awt.geom.AffineTransform;
import java.awt.geom.NoninvertibleTransformException;
import java.awt.geom.Point2D;

public class AffineProbe {
    // Keep the input and inverse values exactly representable in binary.
    static void matrix(AffineTransform transform) {
        double[] m = {91, 92, 93, 94, 95, 96, 97};
        transform.getMatrix(m);
        for (double element : m) {
            System.out.print((int) (element * 16));
            System.out.print(" ");
        }
        System.out.println(transform.getType() + " " + transform.isIdentity()
                + " " + (int) (transform.getDeterminant() * 16)
                + " " + transform.hashCode());
    }

    static void point(Point2D p) {
        System.out.println((int) (p.getX() * 16) + " " + (int) (p.getY() * 16));
    }

    static void pointArrays(AffineTransform transform) {
        Point2D.Double a = new Point2D.Double(1, 2);
        Point2D.Float b = new Point2D.Float(-3, 4);
        Point2D[] source = {null, a, b, a};
        Point2D.Float reuse = new Point2D.Float(0, 0);
        Point2D[] destination = {null, null, null, reuse};
        transform.transform(source, 1, destination, 1, 3);
        System.out.println(destination[0] == null);
        System.out.println(destination[1] instanceof Point2D.Double);
        System.out.println(destination[2] instanceof Point2D.Float);
        System.out.println(destination[3] == reuse);
        for (int i = 1; i < destination.length; i++) point(destination[i]);

        // A null slot in a covariant array requires a checked store.
        Point2D[] doubles = new Point2D.Double[2];
        try {
            transform.transform(source, 1, doubles, 0, 2);
            throw new AssertionError("float stored in double array");
        } catch (ArrayStoreException expected) {
            point(doubles[0]);
            System.out.println(doubles[1] == null);
        }
        doubles[1] = new Point2D.Double();
        transform.transform(source, 2, doubles, 1, 1);
        point(doubles[1]);

        // Reference arrays are processed in order, so a write can change the next input.
        Point2D[] overlap = {new Point2D.Double(1, 2), null, new Point2D.Float(), null};
        transform.transform(overlap, 0, overlap, 1, 3);
        for (Point2D p : overlap) point(p);
        transform.transform(overlap, 0, overlap, 0, 1);
        point(overlap[0]);

        transform.transform((Point2D[]) null, -1, null, -1, 0);
        transform.transform((Point2D[]) null, -1, null, -1, -1);
        try {
            transform.transform(source, -1, destination, 0, 1);
            throw new AssertionError("negative input offset");
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("bad source");
        }
        Point2D[] shortOutput = new Point2D[1];
        try {
            transform.transform(source, 1, shortOutput, 0, 2);
            throw new AssertionError("short output");
        } catch (ArrayIndexOutOfBoundsException expected) {
            point(shortOutput[0]);
        }
        try {
            transform.transform(source, 0, destination, -1, 1);
            throw new AssertionError("null source");
        } catch (NullPointerException expected) {
            System.out.println("null point first");
        }
        try {
            transform.transform(source, 1, null, 0, 1);
            throw new AssertionError("null output");
        } catch (NullPointerException expected) {
            System.out.println("null destination");
        }

        Point2D[] special = {new Point2D.Double(-0.0, Double.POSITIVE_INFINITY)};
        new AffineTransform().transform(special, 0, special, 0, 1);
        System.out.println(Double.doubleToRawLongBits(special[0].getX()));
        System.out.println(special[0].getY() == Double.POSITIVE_INFINITY);
        AffineTransform.getQuadrantRotateInstance(1).transform(special, 0, special, 0, 1);
        System.out.println(special[0].getX() == Double.NEGATIVE_INFINITY);
        System.out.println(Double.doubleToRawLongBits(special[0].getY()));
        AffineTransform.getScaleInstance(2, -3).transform(source, 1, destination, 1, 1);
        point(destination[1]);
        AffineTransform.getTranslateInstance(10, -5).transform(source, 2, destination, 2, 1);
        point(destination[2]);
    }

    public static void main(String[] args) throws Exception {
        System.out.println(new AffineTransform().toString());
        System.out.println(new AffineTransform(1, 2, 3, 4, 5, 6).toString());
        System.out.println(new AffineTransform(-0.0, 0.5e-15, 1.5e-15,
                -1.0 / 3, Double.NaN, Double.POSITIVE_INFINITY).toString());
        int checksum = 0;
        double[] coefficients = new double[4];
        for (int i = 0; i < 625; i++) {
            int n = i;
            for (int j = 0; j < coefficients.length; j++) {
                coefficients[j] = n % 5 - 2;
                n /= 5;
            }
            checksum = 31 * checksum + new AffineTransform(coefficients).getType();
        }
        System.out.println(checksum);

        AffineTransform t = new AffineTransform();
        matrix(t);
        matrix(AffineTransform.getTranslateInstance(8, -4));
        matrix(AffineTransform.getScaleInstance(2, 2));
        matrix(AffineTransform.getScaleInstance(-2, 4));
        matrix(AffineTransform.getShearInstance(1, 2));
        matrix(AffineTransform.getQuadrantRotateInstance(1));
        matrix(AffineTransform.getQuadrantRotateInstance(-1, 2, 3));

        t.translate(8, -4);
        t.scale(2, 4);
        matrix(t);
        AffineTransform copy = new AffineTransform(t);
        System.out.println(t.equals(copy) + " " + (t.hashCode() == copy.hashCode()));
        t.shear(1, 0.5);
        matrix(t);
        System.out.println(t.equals(copy));
        Point2D.Double source = new Point2D.Double(1, 2);
        Point2D transformed = t.transform(source, null);
        point(source);
        point(transformed);
        Point2D.Double destination = new Point2D.Double();
        System.out.println(t.inverseTransform(transformed, destination) == destination);
        point(destination);
        System.out.println(t.transform(source, source) == source);
        point(source);
        AffineTransform inverse = t.createInverse();
        point(inverse.transform(transformed, null));
        matrix(inverse);
        t.invert();
        System.out.println(t.equals(inverse));
        t.concatenate(copy);
        matrix(t);
        t.preConcatenate(AffineTransform.getTranslateInstance(2, 3));
        matrix(t);

        AffineTransform full = new AffineTransform(new double[] {1, 2, 3, 4, 5, 6});
        matrix(full);
        pointArrays(full);
        matrix(new AffineTransform(new float[] {2, 0, 0, 4}));
        System.out.println(full.equals(new AffineTransform(1, 2, 3, 4, 5, 6)));
        double[] linear = new double[4];
        full.getMatrix(linear);
        matrix(new AffineTransform(linear));

        double[] xy = {1, 2, 3, 4, 5, 6, 7};
        full.transform(xy, 0, xy, 1, 3);
        for (double element : xy) System.out.println((int) element);
        full.inverseTransform(xy, 1, xy, 0, 3);
        for (double element : xy) System.out.println((int) element);
        float[] reduced = new float[6];
        full.transform(xy, 0, reduced, 0, 3);
        full.transform(reduced, 0, reduced, 2, 2);
        full.transform(reduced, 0, xy, 1, 3);
        full.deltaTransform(xy, 1, xy, 0, 3);
        for (double element : xy) System.out.println((int) element);
        try {
            full.transform(xy, -1, xy, 0, 1);
            throw new AssertionError("negative offset accepted");
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("bounds");
        }
        matrix(AffineTransform.getRotateInstance(Math.PI / 2, 1, 2));
        point(AffineTransform.getRotateInstance(3, 4).deltaTransform(new Point2D.Float(5, 0), null));
        matrix(new AffineTransform(1, -0.0, 0, 1, 0, 0));
        t.setToIdentity();
        matrix(t);
        t.setToScale(0, 2);
        try {
            t.createInverse();
            throw new AssertionError("singular transform accepted");
        } catch (NoninvertibleTransformException expected) {
            System.out.println("singular");
        }
        try {
            t.invert();
            throw new AssertionError("singular mutation accepted");
        } catch (NoninvertibleTransformException expected) {
            matrix(t);
        }
    }
}
