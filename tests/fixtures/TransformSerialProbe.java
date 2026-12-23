import java.awt.font.TransformAttribute;
import java.awt.font.TextAttribute;
import java.text.AttributedCharacterIterator.Attribute;
import java.awt.geom.AffineTransform;
import java.io.*;

public class TransformSerialProbe {
    private static AffineTransform matrix() {
        return new AffineTransform(2.25, -3, 4.75, 5, -6.5, 7);
    }

    private static void write(ObjectOutputStream out) throws IOException {
        AffineTransform source = matrix();
        TransformAttribute attribute = new TransformAttribute(source);
        TransformAttribute empty = new TransformAttribute(null);
        out.writeObject(source);
        out.writeObject(attribute);
        out.writeObject(attribute);
        out.writeObject(empty);
        out.writeObject(empty);
        out.writeObject(TransformAttribute.IDENTITY);
        out.writeObject(AffineTransform.getTranslateInstance(4, -8));
        out.writeObject(new AffineTransform());
        out.writeObject(TextAttribute.TRANSFORM);
        out.writeObject(TextAttribute.TRACKING);
        out.writeObject(TextAttribute.TRANSFORM);
        out.writeObject(Attribute.LANGUAGE);
        System.out.println(empty.isIdentity() + " " + empty.hashCode() + " " + empty.equals(TransformAttribute.IDENTITY));
    }

    private static void read(ObjectInputStream in) throws Exception {
        AffineTransform source = (AffineTransform) in.readObject();
        TransformAttribute attr = (TransformAttribute) in.readObject();
        if (!source.equals(matrix()) || !attr.getTransform().equals(source) || attr != in.readObject())
            throw new AssertionError("matrix or handle");
        System.out.println(source.getType() + " " + attr.isIdentity() + " " + attr.hashCode());
        source.setToIdentity();
        attr.getTransform().setToIdentity();
        if (!attr.getTransform().equals(matrix())) throw new AssertionError("defensive copy");
        for (int i = 0; i < 3; i++) {
            if (in.readObject() != TransformAttribute.IDENTITY)
                throw new AssertionError("identity replacement " + i);
        }
        AffineTransform shift = (AffineTransform) in.readObject();
        AffineTransform unit = (AffineTransform) in.readObject();
        if (shift.getType() != AffineTransform.TYPE_TRANSLATION || !unit.isIdentity())
            throw new AssertionError("transient matrix state");
        System.out.println(shift.getTranslateX() + " " + shift.getTranslateY());
        if (in.readObject() != TextAttribute.TRANSFORM || in.readObject() != TextAttribute.TRACKING
                || in.readObject() != TextAttribute.TRANSFORM || in.readObject() != Attribute.LANGUAGE)
            throw new AssertionError("attribute keys");
    }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                write(out);
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                read(in);
            }
        }
    }
}
