import java.io.*;
import java.sql.*;
import java.util.*;
import javax.sql.rowset.serial.*;

public class RowSerialStreamProbe {
    public static class Pair implements SQLData {
        public String tag;
        public int value;
        public Pair() {}
        public String getSQLTypeName(){return "Pair";}
        public void writeSQL(SQLOutput out) throws SQLException {
            out.writeString(tag); out.writeInt(value);
        }
        public void readSQL(SQLInput in,String name) throws SQLException {
            tag=in.readString();value=in.readInt();
        }
    }
    public static void main(String[] args) throws Exception {
        Vector<Object> data = new Vector<>();
        Map<String,Class<?>> mapping = new HashMap<>();
        SQLOutput out = new SQLOutputImpl(data,mapping);
        out.writeBoolean(true);out.writeByte((byte)7);out.writeShort((short)-88);
        out.writeInt(123);out.writeLong(1L<<45);out.writeDouble(3.5);out.writeFloat(7.25f);
        out.writeNString("東京");out.writeString(null);out.writeBytes(new byte[]{4,5});
        out.writeCharacterStream(new StringReader("alpha\nbeta"));
        SQLInput in = new SQLInputImpl(data.toArray(),mapping);
        System.out.println(in.wasNull());
        System.out.println(in.readBoolean()+" "+in.readByte()+" "+in.readShort());
        System.out.println(in.readInt()+" "+in.readLong()+" "+in.readDouble()+" "+in.readFloat());
        System.out.println(in.readNString()+" "+in.wasNull()+" "+in.readString()+" "+in.wasNull());
        System.out.println(Arrays.toString(in.readBytes())+" "+in.wasNull());
        System.out.println(in.readString()+" "+in.readString());
        try {in.readString();}catch(SQLException e){System.out.println("end");}
        Pair pair = new Pair();pair.tag="demo";pair.value=37;
        SerialStruct struct = new SerialStruct(pair,mapping);
        Object[] attrs = struct.getAttributes();
        attrs[0] = "changed";
        System.out.println(struct.getSQLTypeName()+" "+Arrays.toString(struct.getAttributes(mapping)));
        System.out.println(struct.equals(struct.clone())+" "+struct.hashCode());
        mapping.put("Pair",Pair.class);
        Pair decoded = (Pair) new SQLInputImpl(new Object[]{struct},mapping).readObject();
        System.out.println(decoded.tag+" "+decoded.value);
        SerialJavaObject object = new SerialJavaObject(pair);
        System.out.println((object.getObject()==pair)+" "+object.getFields().length+" "+object.equals(object.clone()));
    }
}
