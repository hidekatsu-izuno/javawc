package builtinfield;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.lang.reflect.Field;
import java.math.BigDecimal;

public final class BuiltinFieldTransferBody extends DataOutputStream
        implements BuiltinFieldTransferProbe.Access {
    public BuiltinFieldTransferBody() {
        super(new ByteArrayOutputStream());
    }

    public Object read(Field field, Object receiver) throws Exception {
        return field.get(receiver);
    }

    public void write(Field field, Object receiver, Object value) throws Exception {
        field.set(receiver, value);
    }

    public long writeByte(Field field, Object receiver, byte value) throws Exception {
        field.setByte(receiver, value);
        return field.getLong(receiver);
    }

    public double writeFloat(Field field, Object receiver, float value) throws Exception {
        field.setFloat(receiver, value);
        return field.getDouble(receiver);
    }

    public boolean check(Field field, Object receiver) {
        return field.canAccess(receiver);
    }

    public boolean override(Field field) {
        return field.trySetAccessible();
    }

    public String failure(Field field, Object receiver, Object value) {
        try {
            field.set(receiver, value);
            return "accepted";
        } catch (IllegalAccessException failure) {
            return "access";
        } catch (IllegalArgumentException failure) {
            return "argument";
        } catch (NullPointerException failure) {
            return "null";
        }
    }

    public Field zeroField() throws Exception {
        return BigDecimal.class.getDeclaredField("ZERO");
    }

    public BigDecimal zero() {
        return BigDecimal.ZERO;
    }

    public void writeStreamByte(int value) throws Exception {
        writeByte(value);
    }
}
