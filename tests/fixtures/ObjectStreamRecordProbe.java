import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.Serializable;

public class ObjectStreamRecordProbe {
    record Plain(int id, String label) implements Serializable {}

    record Explicit(long id) implements Serializable {
        private static final long serialVersionUID = 123456789L;
    }

    public static void main(String[] args) {
        for (Class<?> type : new Class<?>[] {Plain.class, Explicit.class}) {
            ObjectStreamClass descriptor = ObjectStreamClass.lookup(type);
            System.out.println(descriptor.getName() + "=" + descriptor.getSerialVersionUID()
                    + "/" + (descriptor.forClass() == type));
            for (ObjectStreamField field : descriptor.getFields()) {
                System.out.println(field + "/" + field.getOffset());
            }
        }
    }
}
