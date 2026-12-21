import java.awt.font.TransformAttribute;
import java.awt.geom.AffineTransform;
import java.io.Serializable;

public class TransformAttributeProbe {
    public static void main(String[] args) {
        TransformAttribute identity = TransformAttribute.IDENTITY;
        TransformAttribute empty = new TransformAttribute(null);
        TransformAttribute unit = new TransformAttribute(new AffineTransform());
        System.out.println(identity == TransformAttribute.IDENTITY);
        System.out.println(identity instanceof Serializable);
        System.out.println(identity.isIdentity() + " " + identity.hashCode()
                + " " + identity.equals(empty) + " " + unit.equals(identity));
        identity.getTransform().translate(3, 5);
        System.out.println(identity.getTransform().isIdentity());
        AffineTransform source = new AffineTransform(2, 3, 4, 5, 6, 7);
        TransformAttribute value = new TransformAttribute(source);
        TransformAttribute same = new TransformAttribute(source);
        source.setToIdentity();
        AffineTransform copy = value.getTransform();
        copy.setToIdentity();
        System.out.println(value.isIdentity() + " " + value.getTransform().getScaleX()
                + " " + value.getTransform().getTranslateY() + " " + value.hashCode());
        System.out.println(value.equals(same) + " " + (value.hashCode() == same.hashCode())
                + " " + value.equals(null) + " " + value.equals(source)
                + " " + identity.equals(value) + " " + value.equals(identity));
    }
}
