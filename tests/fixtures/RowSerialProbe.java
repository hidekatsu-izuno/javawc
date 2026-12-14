import java.sql.*;
import java.util.*;
import java.io.*;
import javax.sql.rowset.serial.*;

public class RowSerialProbe {
    interface Action {void run() throws Exception;}
    static void invalid(Action f) throws Exception {
        try {f.run();throw new AssertionError();}
        catch (SerialException e){ System.out.println(e instanceof SQLException); }
    }
    public static void main(String[] args) throws Exception {
        byte[] data = {1,2,3,4};
        SerialBlob blob = new SerialBlob(data);
        data[2] = 6;
        SerialBlob copy = (SerialBlob) blob.clone();
        System.out.println(blob.length() + " " + Arrays.toString(blob.getBytes(2, 3)));
        System.out.println(blob.equals(copy) + " " + blob.hashCode());
        System.out.println(blob.position(new byte[]{2,3},1) + " " + blob.position(new byte[]{4}, 5));
        System.out.println(blob.setBytes(2, new byte[]{7,8,9}, 1, 2));
        System.out.println(blob.setBytes(5, new byte[]{11,12}));
        System.out.println(Arrays.toString(blob.getBytes(1, 100)));
        System.out.println(blob.equals(copy) + " " + copy.getBinaryStream().read() + " " + blob.getBinaryStream(2, 3).read());
        blob.truncate(2);
        System.out.println(blob.length() + " " + blob.hashCode());
        invalid(() -> blob.getBytes(0,1));
        invalid(() -> blob.setBinaryStream(1));
        blob.free();
        blob.free();
        invalid(blob::length);
        SerialClob clob = new SerialClob("foo東京".toCharArray());
        SerialClob original = (SerialClob) clob.clone();
        System.out.println(clob.length() + " " + clob.getSubString(4,2));
        System.out.println(clob.position("東京",1) + " " + clob.equals(original));
        System.out.println(clob.setString(2,"#ab#",1,2));
        System.out.println(clob.setString(6,"!"));
        System.out.println(clob.getSubString(1,6) + " " + clob.hashCode() + " " + clob.equals(original));
        System.out.println(clob.getCharacterStream().read() + " " + clob.getCharacterStream(1,3).read());
        clob.truncate(3);
        System.out.println(clob.getSubString(1, 3));
        invalid(() -> clob.getSubString(2,3));
        invalid(clob::getAsciiStream);
        clob.free();invalid(clob::getCharacterStream);
        SerialException e = new SerialException("bad");
        System.out.println(e.getMessage() + " " + e.getSQLState() + " " + e.getErrorCode());
    }
}
