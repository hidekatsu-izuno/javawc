import java.io.*;
import java.util.*;
import javax.management.*;
import javax.management.remote.JMXPrincipal;
import javax.management.relation.*;

public class JmxRelationWireProbe {
    static Object[] sample() throws Exception {
        ObjectName member = new ObjectName("group:type=Member,id=7");
        List<ObjectName> names = Collections.singletonList(member);
        RoleList roles = new RoleList();
        roles.add(new Role("owner", names));
        roles.add(new Role("empty", new ArrayList<ObjectName>()));
        RoleUnresolvedList problems = new RoleUnresolvedList();
        problems.add(new RoleUnresolved("denied", names, RoleStatus.ROLE_NOT_WRITABLE));
        problems.add(new RoleUnresolved("missing", null, RoleStatus.NO_ROLE_WITH_NAME));
        RoleResult result = new RoleResult(roles, problems);
        RoleInfo owner = new RoleInfo("owner", "java.lang.String", true, false, 1, 3, "primary");
        RoleInfo other = new RoleInfo("other", "java.lang.Object", false, true, 0, RoleInfo.ROLE_CARDINALITY_INFINITY, null);
        RelationTypeSupport group = new RelationTypeSupport("team", new RoleInfo[]{owner, other});
        roles.asList();
        problems.asList();
        AttributeList attributes = new AttributeList();
        attributes.add(new Attribute("member", member));
        attributes.add(new Attribute("roles", result));
        return new Object[]{result, member, result.getRoles(), result.getRolesUnresolved(),
                result.getRoles().get(0), result.getRolesUnresolved().get(1),
                new RoleResult(null, null), group, owner, roles, problems, attributes,
                new ObjectInstance(member, "example.Member"), new JMXPrincipal("alice"), "after"};
    }

    static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    static void verify(Object[] graph) throws Exception {
        RoleResult result = (RoleResult)graph[0];
        RoleList roles = result.getRoles();
        RoleUnresolvedList errors = result.getRolesUnresolved();
        check(roles == graph[2] && errors == graph[3], "list identity");
        check(roles.size() == 2 && errors.size() == 2, "list sizes");
        Role owner = roles.asList().get(0);
        check(owner == graph[4] && owner.getRoleName().equals("owner"), "role");
        check(owner.getRoleValue().get(0) == graph[1], "member identity");
        check(roles.asList().get(1).getRoleValue().isEmpty(), "empty list");
        RoleUnresolved denied = errors.asList().get(0);
        check(denied.getRoleValue().get(0) == graph[1] && denied.getRoleName().equals("denied")
                && denied.getProblemType() == RoleStatus.ROLE_NOT_WRITABLE, "unresolved");
        RoleUnresolved missing = errors.asList().get(1);
        check(missing == graph[5] && missing.getRoleValue() == null
                && missing.getProblemType() == RoleStatus.NO_ROLE_WITH_NAME, "null role value");
        RoleResult empty = (RoleResult)graph[6];
        check(empty.getRoles() == null && empty.getRolesUnresolved() == null, "null lists");
        RelationTypeSupport group = (RelationTypeSupport)graph[7];
        check(group.getRelationTypeName().equals("team") && group.getRoleInfos().size() == 2, "type");
        RoleInfo info = group.getRoleInfo("owner");
        check(info != graph[8] && info.getName().equals("owner") && info.isReadable() && !info.isWritable()
                && info.getRefMBeanClassName().equals("java.lang.String") && info.getDescription().equals("primary")
                && info.getMinDegree() == 1 && info.getMaxDegree() == 3, "owner info");
        RoleInfo other = group.getRoleInfo("other");
        check(!other.isReadable() && other.isWritable() && other.getDescription() == null
                && other.getMinDegree() == 0 && other.getMaxDegree() == -1, "other info");
        RoleList original = (RoleList)graph[9];
        RoleUnresolvedList rejected = (RoleUnresolvedList)graph[10];
        original.add((Object)"legacy");
        rejected.add((Object)"legacy");
        try { original.asList(); throw new AssertionError("unchecked role"); }
        catch (IllegalArgumentException expected) {}
        try { rejected.asList(); throw new AssertionError("unchecked error"); }
        catch (IllegalArgumentException expected) {}
        AttributeList attrs = (AttributeList)graph[11];
        check(attrs.asList().get(0).getValue() == graph[1] && attrs.asList().get(1).getValue() == result,
                "attribute identity");
        ObjectInstance instance = (ObjectInstance)graph[12];
        check(instance.getObjectName() == graph[1] && instance.getClassName().equals("example.Member"), "instance");
        check(graph[13].equals(new JMXPrincipal("alice")), "principal");
        check(graph[14].equals("after"), "stream alignment");
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 2) {
            try (ObjectInputStream invalid = new ObjectInputStream(
                    new ByteArrayInputStream(Base64.getDecoder().decode(args[1])))) {
                invalid.readObject();
                throw new AssertionError("null principal name accepted");
            } catch (InvalidObjectException e) {
                check("illegal null input".equals(e.getMessage()), "invalid principal message");
            }
        }
        Object[] graph;
        if (args.length == 0) graph = sample();
        else try (ObjectInputStream input = new ObjectInputStream(
                new ByteArrayInputStream(Base64.getDecoder().decode(args[0])))) {
            graph = (Object[])input.readObject();
            check(input.readInt() == 1234567, "trailer");
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            output.writeObject(graph);
            output.writeInt(1234567);
        }
        if (args.length != 0) verify(graph);
        System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
    }
}
