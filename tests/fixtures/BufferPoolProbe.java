import java.lang.management.BufferPoolMXBean;
import java.lang.management.ManagementFactory;
import java.nio.ByteBuffer;
import javax.management.MBeanServer;

public class BufferPoolProbe {
    static ByteBuffer live, empty;

    public static void main(String[] args) throws Exception {
        System.out.println(ManagementFactory.getPlatformManagementInterfaces().contains(BufferPoolMXBean.class));
        BufferPoolMXBean direct = null;
        boolean mapped = false;
        for (BufferPoolMXBean bean : ManagementFactory.getPlatformMXBeans(BufferPoolMXBean.class)) {
            if (bean.getName().equals("direct")) direct = bean;
            if (bean.getName().equals("mapped")) mapped = true;
        }
        System.out.println(mapped);
        System.out.println(direct.getObjectName().getCanonicalName());
        long count = direct.getCount();
        long capacity = direct.getTotalCapacity();
        long bytes = direct.getMemoryUsed();
        live = ByteBuffer.allocateDirect(4096);
        live.slice();
        live.duplicate();
        ByteBuffer.allocate(64);
        System.out.println(direct.getCount() == count + 1);
        System.out.println(direct.getTotalCapacity() == capacity + 4096);
        System.out.println(direct.getMemoryUsed() >= bytes + 4096);
        bytes = direct.getMemoryUsed();
        empty = ByteBuffer.allocateDirect(0);
        empty.asReadOnlyBuffer();
        live.asIntBuffer();
        try {
            ByteBuffer.allocateDirect(-1);
            throw new AssertionError("negative capacity");
        } catch (IllegalArgumentException expected) {}
        System.out.println(direct.getCount() == count + 2);
        System.out.println(direct.getTotalCapacity() == capacity + 4096);
        System.out.println(direct.getMemoryUsed() == bytes + 1);
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        System.out.println(server.isRegistered(direct.getObjectName()));
        System.out.println(server.getAttribute(direct.getObjectName(), "Name"));
        System.out.println(((Long)server.getAttribute(direct.getObjectName(), "TotalCapacity")) >= 4096);
        try {
            ManagementFactory.getPlatformMXBean(BufferPoolMXBean.class);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("multiple");
        }
    }
}
