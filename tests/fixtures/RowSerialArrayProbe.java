import java.sql.*;
import java.util.*;
import javax.sql.rowset.serial.*;

public class RowSerialArrayProbe {
    static class Values implements Array {
        final int type;
        final Object[] elements;
        Values(int type, Object... elements) { this.type = type; this.elements = elements; }
        public String getBaseTypeName() { return "test"; }
        public int getBaseType() { return type; }
        public Object getArray() { return elements.clone(); }
        public Object getArray(Map<String,Class<?>> map) { return getArray(); }
        public Object getArray(long index, int count) { throw new UnsupportedOperationException(); }
        public Object getArray(long index, int count, Map<String,Class<?>> map) { return getArray(index, count); }
        public ResultSet getResultSet() { throw new UnsupportedOperationException(); }
        public ResultSet getResultSet(Map<String,Class<?>> map) { return getResultSet(); }
        public ResultSet getResultSet(long index, int count) { return getResultSet(); }
        public ResultSet getResultSet(long index, int count, Map<String,Class<?>> map) { return getResultSet(); }
        public void free() {}
    }

    public static void main(String[] args) throws Exception {
        Values input = new Values(Types.INTEGER, 1, 2, null, 4);
        SerialArray array = new SerialArray(input);
        Object[] copy = (Object[]) array.getArray();
        copy[0] = 100;
        System.out.println(Arrays.toString((Object[])array.getArray()));
        System.out.println(Arrays.toString((Object[])array.getArray(1, 2)));
        System.out.println(array.equals(array.clone()));
        System.out.println(array.hashCode());
        SerialArray outer = new SerialArray(new Values(Types.ARRAY, input), new HashMap<>());
        SerialArray nested = (SerialArray)((Object[])outer.getArray())[0];
        System.out.println(array.equals(nested));
        SerialBlob blob = new SerialBlob(new byte[]{42});
        SerialArray blobs = new SerialArray(new Values(Types.BLOB, blob));
        SerialBlob detached = (SerialBlob)((Object[])blobs.getArray())[0];
        System.out.println(detached != blob && detached.equals(blob));
        array.free();
        try { array.getArray(); } catch (SerialException expected) { System.out.println("freed"); }
    }
}
