import java.awt.Dimension;
import java.awt.Insets;
import java.awt.geom.Dimension2D;
import java.io.*;

public final class AwtSizeProbe {
    static final class Scaled extends Dimension {
        @Override public double getWidth() { return width + 0.125; }
        @Override public void setSize(int w, int h) { super.setSize(w * 2, h); }
    }

    public static void main(String[] args) throws Exception {
        Scaled source = new Scaled();
        source.setSize(new Dimension(4, -5));
        Dimension2D size = new Dimension();
        size.setSize(source);
        System.out.println(source + " " + size + " " + size.getHeight());
        Dimension copy = new Dimension(source);
        Dimension clone = (Dimension) source.clone();
        System.out.println(copy.equals(source) + " " + clone + " " + (clone == source));
        copy.setSize(-2.75, 0.01);
        Dimension saved = copy.getSize();
        copy.setSize(Double.NaN, Double.POSITIVE_INFINITY);
        System.out.println(copy + " " + saved + " " + saved.hashCode());
        saved.width = 70000;
        saved.height = -12;
        System.out.println(saved.hashCode() + " " + saved.equals(null));

        Insets margin = new Insets(1, 2, 3, 4);
        Insets old = (Insets) margin.clone();
        System.out.println(old.equals(margin) + " " + margin.hashCode());
        margin.set(50000, -20, 7, 8);
        margin.right++;
        System.out.println(old + " " + margin + " " + margin.equals(old) + " " + margin.hashCode());

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(saved);
            out.writeObject(margin);
        }
        System.out.println(java.util.Arrays.hashCode(bytes.toByteArray()));
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            System.out.println(in.readObject() + " " + in.readObject());
        }
    }
}
