import java.io.*;
import java.rmi.dgc.*;
import java.rmi.server.*;

public class RmiIdentityProbe {
    public static void main(String[] args) throws Exception {
        UID uid = new UID((short)-7);
        System.out.println(uid);
        System.out.println(uid.hashCode());
        System.out.println(new UID().equals(new UID()));
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        uid.write(new DataOutputStream(buf));
        System.out.println(java.util.Arrays.toString(buf.toByteArray()));
        System.out.println(uid.equals(UID.read(new DataInputStream(new ByteArrayInputStream(buf.toByteArray())))));
        // Nonzero components catch byte-order and sign-extension mistakes.
        buf.reset();
        DataOutputStream fields = new DataOutputStream(buf);
        fields.writeInt(-123456);
        fields.writeLong(0x123456789abcdefL);
        fields.writeShort(Short.MIN_VALUE);
        UID decoded = UID.read(new DataInputStream(new ByteArrayInputStream(buf.toByteArray())));
        System.out.println(decoded);
        System.out.println(decoded.hashCode());
        buf.reset();
        decoded.write(fields);
        System.out.println(java.util.Arrays.toString(buf.toByteArray()));
        ObjID id = new ObjID(ObjID.DGC_ID);
        System.out.println(id);
        System.out.println(id.hashCode());
        System.out.println(id.equals(new ObjID(2)));
        buf.reset();
        ObjectOutputStream out = new ObjectOutputStream(buf);
        id.write(out);
        out.close();
        System.out.println(java.util.Arrays.toString(buf.toByteArray()));
        System.out.println(id.equals(ObjID.read(new ObjectInputStream(new ByteArrayInputStream(buf.toByteArray())))));
        ObjID generated = new ObjID();
        buf.reset();
        out = new ObjectOutputStream(buf);
        generated.write(out);
        out.close();
        ObjID restored = ObjID.read(new ObjectInputStream(new ByteArrayInputStream(buf.toByteArray())));
        System.out.println(generated.equals(restored) && generated.hashCode() == restored.hashCode());
        VMID vm = new VMID();
        Lease lease = new Lease(vm, -1L);
        System.out.println(lease.getVMID() == vm);
        System.out.println(lease.getValue());
        System.out.println(vm.equals(new VMID()));
    }
}
