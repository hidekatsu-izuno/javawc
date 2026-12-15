import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import javax.management.Attribute;
import javax.management.AttributeList;
import javax.management.DynamicMBean;
import javax.management.InstanceNotFoundException;
import javax.management.MBeanInfo;
import javax.management.MBeanException;
import javax.management.ReflectionException;
import javax.management.MBeanServer;
import javax.management.MBeanServerNotification;
import javax.management.NotificationListener;
import javax.management.MBeanServerFactory;
import javax.management.ObjectName;
import javax.management.relation.*;

public class JmxRelationProbe {
    private static void info(RoleInfo info) {
        System.out.println(info);
        System.out.println(info.getName() + "/" + info.getRefMBeanClassName() + "/" +
                info.isReadable() + "/" + info.isWritable() + "/" + info.getMinDegree() +
                "/" + info.getMaxDegree() + "/" + info.getDescription());
        for (int i = -2; i <= 3; i++)
            System.out.println(i + "/" + info.checkMinDegree(i) + "/" + info.checkMaxDegree(i));
    }

    private static void lists(Role role, RoleUnresolved unresolved) {
        RoleList roles = new RoleList(2);
        roles.add(role);
        roles.add(0, (Role) role.clone());
        roles.set(0, role);
        RoleList backup = new RoleList(roles.asList());
        roles.addAll(backup);
        System.out.println(roles.size() + "/" + (roles.asList() == (Object) roles));
        RoleUnresolvedList errors = new RoleUnresolvedList();
        errors.add(unresolved);
        errors.addAll(0, new RoleUnresolvedList(errors.asList()));
        errors.set(0, unresolved);
        RoleResult result = new RoleResult(roles, errors);
        role.setRoleName("changed");
        unresolved.setProblemType(RoleStatus.ROLE_NOT_READABLE);
        roles.clear();
        errors.clear();
        System.out.println(result.getRoles().size() + "/" +
                result.getRoles().asList().get(0).getRoleName() + "/" +
                result.getRolesUnresolved().size() + "/" +
                result.getRolesUnresolved().asList().get(0).getProblemType());
        result.setRoles(null);
        result.setRolesUnresolved(null);
        System.out.println(result.getRoles() + "/" + result.getRolesUnresolved());
        RoleList unchecked = new RoleList();
        unchecked.add((Object) "invalid");
        try {
            unchecked.asList();
        } catch (IllegalArgumentException e) {
            System.out.println("tainted/" + e.getCause().getClass().getName());
        }
        unchecked.clear();
        unchecked.asList();
        try {
            unchecked.add((Object) "invalid");
        } catch (IllegalArgumentException e) {
            System.out.println("checked/" + unchecked.size());
        }
        System.out.println(unchecked.addAll((RoleList) null));
        try {
            errors.add((RoleUnresolved) null);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }

    public static class MutableType extends RelationTypeSupport {
        MutableType(String name) { super(name); }
        void add(RoleInfo role) throws InvalidRelationTypeException { addRoleInfo(role); }
    }

    public static class DerivedInfo extends RoleInfo {
        int reads;
        DerivedInfo() throws Exception { super("owner", "java.lang.Object"); }
        public String getDescription() { reads++; return "derived"; }
    }

    private static void types() throws Exception {
        DerivedInfo owner = new DerivedInfo();
        RoleInfo other = new RoleInfo("member", "java.lang.String");
        for (RoleInfo[] bad : new RoleInfo[][]{null, {}, {owner, null}, {owner, owner}}) {
            try {
                new RelationTypeSupport("group", bad);
                throw new AssertionError("invalid roles accepted");
            } catch (IllegalArgumentException | InvalidRelationTypeException e) {
                System.out.println(e.getClass().getName() + "/" + e.getMessage() + "/" + owner.reads);
            }
        }
        RoleInfo[] roles = {owner, other};
        RelationType group = new RelationTypeSupport("group", roles);
        roles[0] = null;
        group.getRoleInfos().clear();
        RoleInfo saved = group.getRoleInfo("owner");
        System.out.println(group.getRelationTypeName() + "/" + group.getRoleInfos().size() + "/" +
                (saved != owner) + "/" + (saved == group.getRoleInfo("owner")) + "/" +
                saved.getDescription() + "/" + owner.reads);
        try { group.getRoleInfo("Owner"); }
        catch (RoleInfoNotFoundException e) { System.out.println(e.getMessage()); }
        try { group.getRoleInfo(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        MutableType type = new MutableType("derived");
        type.add(other);
        try { type.add(other); }
        catch (InvalidRelationTypeException e) { System.out.println(e.getMessage()); }
        try { type.add(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        System.out.println(type.getRoleInfos().size() + "/" + (type.getRoleInfo("member") != other));
    }

    public static class ReportedBean implements DynamicMBean {
        String reported = "java.lang.String";
        public MBeanInfo getMBeanInfo() {
            return new MBeanInfo(reported, "test", null, null, null, null);
        }
        public Object getAttribute(String key) { return null; }
        public void setAttribute(Attribute value) {}
        public AttributeList getAttributes(String[] keys) { return new AttributeList(); }
        public AttributeList setAttributes(AttributeList values) { return new AttributeList(); }
        public Object invoke(String op, Object[] args, String[] signature) { return null; }
    }

    private static void checkRoles(RelationServiceMBean api, MBeanServer server, ObjectName service)
            throws Exception {
        ObjectName other = new ObjectName("test:type=Reported");
        ReportedBean bean = new ReportedBean();
        server.registerMBean(bean, other);
        try {
            for (String name : new String[]{"java.lang.String", "java.lang.CharSequence",
                    "javax.management.DynamicMBean", "java.lang.Number", "test.Missing", null}) {
                System.out.println(name + "/" + server.isInstanceOf(other, name));
            }
            bean.reported = "java.lang.Integer";
            System.out.println(server.isInstanceOf(other, "java.lang.Number"));
            String expected = "javax.management.relation.RelationServiceMBean";
            api.createRelationType("checks", new RoleInfo[]{
                    new RoleInfo("locked", expected, false, false),
                    new RoleInfo("open", expected, true, true, 1, 1, null)
            });
            for (String role : new String[]{"missing", "locked", "open"}) {
                System.out.println(role + "/" + api.checkRoleReading(role, "checks"));
            }
            ArrayList<ObjectName> refs = new ArrayList<>();
            Role locked = new Role("locked", refs);
            System.out.println(api.checkRoleWriting(locked, "checks", false) + "/" +
                    api.checkRoleWriting(locked, "checks", true));
            refs.add(service);
            System.out.println(api.checkRoleWriting(new Role("locked", refs), "checks", true));
            System.out.println(api.checkRoleWriting(new Role("missing", refs), "checks", false));
            System.out.println(api.checkRoleWriting(new Role("open", refs), "checks", false));
            refs.add(other);
            System.out.println(api.checkRoleWriting(new Role("open", refs), "checks", false));
            refs.remove(0);
            Role wrong = new Role("open", refs);
            System.out.println(api.checkRoleWriting(wrong, "checks", false));
            refs.set(0, null);
            System.out.println(api.checkRoleWriting(new Role("open", refs), "checks", false));
            try { api.checkRoleWriting(wrong, "checks", null); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
            try { api.checkRoleReading("open", "unknown"); }
            catch (RelationTypeNotFoundException e) { System.out.println(e.getMessage()); }
            api.removeRelationType("checks");
        } finally {
            server.unregisterMBean(other);
        }
        try { server.isInstanceOf(other, "java.lang.Object"); }
        catch (InstanceNotFoundException e) { System.out.println(e.getClass().getName()); }
        ArrayList<ObjectName> absent = new ArrayList<>();
        absent.add(other);
        System.out.println(api.checkRoleWriting(new Role("owner", absent), "built", false));
    }

    private static void support() throws Exception {
        ObjectName serviceName = new ObjectName("test:type=Service");
        ObjectName relationName = new ObjectName("test:type=Relation");
        ObjectName member = new ObjectName("test:type=Member");
        ArrayList<ObjectName> refs = new ArrayList<>();
        refs.add(member);
        refs.add(member);
        Role owner = new Role("owner", refs);
        RoleList roles = new RoleList();
        roles.add(owner);
        RelationSupportMBean local = new RelationSupport("r1", serviceName, "group", roles);
        System.out.println(local.getRelationId() + "/" + local.getRelationServiceName() + "/" +
                local.getRelationTypeName() + "/" + local.isInRelationService());
        local.setRelationServiceManagementFlag(true);
        System.out.println(local.isInRelationService());
        try { local.setRelationServiceManagementFlag(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        roles.add(owner);
        try { new RelationSupport("bad", serviceName, "group", roles); }
        catch (InvalidRoleValueException e) { System.out.println(e.getMessage()); }
        try { new RelationSupport("bad", serviceName, null, "group", null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        System.out.println(new RelationSupport("empty", serviceName, "group", null).retrieveAllRoles().size());
        roles.clear();
        owner.getRoleValue().clear();
        local.retrieveAllRoles().clear();
        local.getReferencedMBeans().get(member).clear();
        System.out.println(local.getRoleCardinality("owner") + "/" + local.getReferencedMBeans().get(member));
        local.retrieveAllRoles().asList().get(0).getRoleValue().remove(0);
        System.out.println(local.getRoleCardinality("owner"));
        try { local.getRoleCardinality("missing"); }
        catch (RoleNotFoundException e) { System.out.println(e.getMessage()); }

        MBeanServer server = MBeanServerFactory.newMBeanServer();
        RelationService service = new RelationService(true);
        service.createRelationType("group", new RoleInfo[]{
            new RoleInfo("owner", "java.lang.Object"),
            new RoleInfo("hidden", "java.lang.Object", false, true)
        });
        server.registerMBean(service, serviceName);
        server.registerMBean(local, relationName);
        System.out.println(server.getAttribute(relationName, "RelationId"));
        System.out.println(local.getRole("owner"));
        roles.add(new Role("owner", refs));
        roles.add(new Role("hidden", refs));
        Relation relation = new RelationSupport("r2", serviceName, server, "group", roles);
        relation.getRole("owner").clear();
        System.out.println(relation.getRoleCardinality("owner"));
        try { relation.getRole("hidden"); }
        catch (RoleNotFoundException e) { System.out.println(e.getMessage()); }
        RoleResult result = relation.getRoles(new String[]{"owner", "missing", "hidden", "owner"});
        System.out.println(result.getRoles().size());
        for (RoleUnresolved failure : result.getRolesUnresolved().asList()) {
            System.out.println(failure.getRoleName() + "/" + failure.getProblemType());
        }
        RoleResult all = relation.getAllRoles();
        System.out.println(all.getRoles().size() + "/" + all.getRolesUnresolved().size());
        server.unregisterMBean(relationName);
        server.unregisterMBean(serviceName);
        try { relation.getRole("owner"); }
        catch (RelationServiceNotRegisteredException e) { System.out.println(e.getClass().getName()); }
    }

    private static void references() throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("test:type=References");
        ObjectName a = new ObjectName("test:type=Member,id=a");
        ObjectName alias = new ObjectName("test:id=a,type=Member");
        ObjectName b = new ObjectName("test:type=Member,id=b");
        ObjectName c = new ObjectName("test:type=Member,id=c");
        RelationService service = new RelationService(true);
        RelationServiceMBean api = service;
        server.registerMBean(service, name);
        for (ObjectName member : new ObjectName[]{a, b, c}) {
            server.registerMBean(new ReportedBean(), member);
        }
        RoleInfo[] infos = {
            new RoleInfo("from", "java.lang.Object", true, true, 0, 4, null),
            new RoleInfo("to", "java.lang.Object", true, true, 0, 4, null)
        };
        api.createRelationType("group", infos);
        api.createRelationType("other", infos);
        RoleList roles = new RoleList();
        roles.add(new Role("from", Arrays.asList(a, alias)));
        roles.add(new Role("to", Arrays.asList(b, b, a)));
        api.createRelation("r1", "group", roles);
        RoleList second = new RoleList();
        second.add(new Role("from", Arrays.asList(a)));
        second.add(new Role("to", Arrays.asList(b, c)));
        api.createRelation("r2", "other", second);

        Map<String, List<String>> found = api.findReferencingRelations(alias, null, null);
        System.out.println(found.size() + "/" + found.get("r1") + "/" + found.get("r2"));
        found.get("r1").clear();
        found.clear();
        System.out.println(api.findReferencingRelations(a, "group", null).get("r1"));
        System.out.println(api.findReferencingRelations(a, "group", "from").get("r1"));
        System.out.println(api.findReferencingRelations(a, null, "to").size() + "/" +
                api.findReferencingRelations(a, "missing", null).size());
        Map<ObjectName, List<String>> related = api.findAssociatedMBeans(a, null, null);
        System.out.println(related.size() + "/" + related.containsKey(a) + "/" +
                related.get(b).size() + "/" + related.get(c));
        related.get(b).clear();
        System.out.println(api.findAssociatedMBeans(alias, null, "to").get(b) + "/" +
                api.findAssociatedMBeans(a, "group", null).containsKey(c) + "/" +
                api.findAssociatedMBeans(a, null, "missing").size());
        try { api.findReferencingRelations(null, null, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { api.findAssociatedMBeans(null, null, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }

        List<ObjectName> old = Arrays.asList(a, alias);
        api.updateRoleMap("r1", new Role("from", Arrays.asList(alias, c)), old);
        System.out.println(api.findReferencingRelations(a, "group", null).get("r1") + "/" +
                api.findReferencingRelations(c, "group", null).get("r1") + "/" + old.size());
        api.removeRelation("r1");
        System.out.println(api.findReferencingRelations(c, null, null).size() + "/" +
                api.findAssociatedMBeans(a, null, null).get(b));
        api.removeRelationType("other");
        System.out.println(api.findReferencingRelations(b, null, null).isEmpty() + "/" +
                api.findAssociatedMBeans(a, null, null).isEmpty());
        for (ObjectName member : new ObjectName[]{a, b, c, name}) server.unregisterMBean(member);
    }

    // The outer exception deliberately has a different message from the cause.
    public static class FailingRelation implements DynamicMBean {
        final ObjectName service;
        boolean registered;
        boolean rejectId = true;
        FailingRelation(ObjectName service) { this.service = service; }
        public MBeanInfo getMBeanInfo() {
            return new MBeanInfo("javax.management.relation.Relation", "test", null, null, null, null);
        }
        public Object getAttribute(String key) throws MBeanException {
            if ("RelationId".equals(key) && !rejectId) return "faulty";
            if ("RelationServiceName".equals(key)) return service;
            if ("RelationTypeName".equals(key) && !registered) return "group";
            throw new MBeanException(new Exception("cause-" + key), "wrapper-" + key);
        }
        public void setAttribute(Attribute attr) throws MBeanException {
            if ("Role".equals(attr.getName()))
                throw new MBeanException(new InvalidRoleValueException("invalid"), "wrapper");
        }
        public AttributeList getAttributes(String[] names) { return new AttributeList(); }
        public AttributeList setAttributes(AttributeList values) { return new AttributeList(); }
        public Object invoke(String op, Object[] args, String[] signature)
                throws MBeanException, ReflectionException {
            if ("retrieveAllRoles".equals(op)) {
                RoleList roles = new RoleList();
                roles.add(new Role("members", new ArrayList<ObjectName>()));
                return roles;
            }
            if ("getRole".equals(op) || "getRoleCardinality".equals(op))
                throw new MBeanException(new RoleNotFoundException("absent-" + op), "wrapper");
            if ("getRoles".equals(op))
                throw new ReflectionException(new NoSuchMethodException(op), "reflection");
            throw new MBeanException(new Exception("cause-" + op), "wrapper-" + op);
        }
    }

    private static void externalFailures() throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        RelationService service = new RelationService(false);
        ObjectName owner = new ObjectName("test:type=FailureService");
        ObjectName name = new ObjectName("test:type=FailingRelation");
        server.registerMBean(service, owner);
        service.createRelationType("group", new RoleInfo[]{
                new RoleInfo("members", "java.lang.Object", true, true, 0, 3, null)});
        FailingRelation bean = new FailingRelation(owner);
        server.registerMBean(bean, name);
        try {
            service.addRelation(name);
            throw new AssertionError();
        } catch (RuntimeException expected) {
            System.out.println(expected + "/" + service.hasRelation("faulty"));
        }
        bean.rejectId = false;
        service.addRelation(name);
        bean.registered = true;
        for (int i = 0; i < 8; i++) {
            try {
                switch (i) {
                    case 0: service.getRelationTypeName("faulty"); break;
                    case 1: service.getAllRoles("faulty"); break;
                    case 2: service.getReferencedMBeans("faulty"); break;
                    case 3: service.getRole("faulty", "members"); break;
                    case 4: service.getRoleCardinality("faulty", "members"); break;
                    case 5: service.getRoles("faulty", new String[]{"members"}); break;
                    case 6: service.setRole("faulty", new Role("members", new ArrayList<ObjectName>())); break;
                    case 7: service.setRoles("faulty", new RoleList()); break;
                }
                throw new AssertionError(i);
            } catch (Exception expected) {
                System.out.println(i + "/" + expected + "/" + expected.getCause());
            }
        }
    }

    private static void externalRelations() throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        RelationService service = new RelationService(false);
        RelationServiceMBean api = service;
        ObjectName owner = new ObjectName("test:type=ExternalService");
        ObjectName name = new ObjectName("test:type=ExternalRelation");
        ObjectName member = new ObjectName("test:type=Member");
        server.registerMBean(service, owner);
        server.registerMBean(new ReportedBean(), member);
        api.createRelationType("group", new RoleInfo[]{
            new RoleInfo("members", "java.lang.Object", true, true, 0, 3, null),
            new RoleInfo("optional", "java.lang.Object", true, true, 0, 1, null)
        });
        RoleList roles = new RoleList();
        roles.add(new Role("members", Arrays.asList(member)));
        try { api.addRelation(owner); }
        catch (NoSuchMethodException e) { System.out.println(e.getMessage()); }
        server.registerMBean(new RelationSupport("external", member, "group", roles), name);
        try { api.addRelation(name); }
        catch (InvalidRelationServiceException e) { System.out.println(e.getMessage()); }
        server.unregisterMBean(name);
        RelationSupport relation = new RelationSupport("external", owner, "group", roles);
        server.registerMBean(relation, name);
        ArrayList<String> events = new ArrayList<>();
        service.addNotificationListener((event, data) -> {
            RelationNotification n = (RelationNotification) event;
            events.add(n.getType() + "/" + n.getRelationId() + "/" + n.getObjectName());
        }, null, null);
        api.addRelation(name);
        try { api.addRelation(name); }
        catch (InvalidRelationIdException e) { System.out.println(e.getMessage()); }
        System.out.println(api.isRelation(name) + "/" + api.isRelationMBean("external") + "/" +
                relation.isInRelationService() + "/" + api.getRelationTypeName("external") + "/" +
                api.getRole("external", "optional"));
        api.setRole("external", new Role("members", Arrays.asList(member, owner)));
        System.out.println(relation.getRole("members") + "/" +
                api.getReferencedMBeans("external").get(owner) + "/" +
                api.findAssociatedMBeans(member, "group", "members").get(owner));
        relation.setRole(new Role("members", Arrays.asList(member)));
        System.out.println(api.getRole("external", "members") + "/" +
                api.getAllRoles("external").getRoles().size() + "/" +
                api.getRoles("external", new String[]{"members", "missing"})
                        .getRolesUnresolved().size());
        try { api.getRole("external", "missing"); }
        catch (RoleNotFoundException e) { System.out.println(e.getMessage()); }
        server.unregisterMBean(member);
        System.out.println(api.getRoleCardinality("external", "members"));
        api.purgeRelations();
        System.out.println(api.getRole("external", "members"));
        server.unregisterMBean(name);
        System.out.println(api.isRelation(name) + "/" + api.hasRelation("external") + "/" + events);
        server.unregisterMBean(owner);
    }

    private static void purge(boolean immediate) throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName delegate = new ObjectName("JMImplementation:type=MBeanServerDelegate");
        ObjectName serviceName = new ObjectName("test:type=PurgeService");
        ObjectName target = new ObjectName("test:type=Target");
        ObjectName survivor = new ObjectName("test:type=Survivor");
        RelationService service = new RelationService(immediate);
        try { service.purgeRelations(); }
        catch (RelationServiceNotRegisteredException e) { System.out.println(e.getMessage()); }
        server.registerMBean(service, serviceName);
        server.registerMBean(new ReportedBean(), survivor);
        ArrayList<String> lifecycle = new ArrayList<>();
        long[] previous = {0L};
        NotificationListener watcher = (event, data) -> {
            MBeanServerNotification n = (MBeanServerNotification) event;
            lifecycle.add(n.getType() + "/" + n.getMBeanName() + "/" + delegate.equals(n.getSource())
                    + "/" + (previous[0] < n.getSequenceNumber()));
            previous[0] = n.getSequenceNumber();
        };
        server.addNotificationListener(delegate, watcher, null, null);
        server.registerMBean(new ReportedBean(), target);
        service.createRelationType("required", new RoleInfo[]{
            new RoleInfo("members", "java.lang.Object")
        });
        service.createRelationType("optional", new RoleInfo[]{
            new RoleInfo("members", "java.lang.Object", true, true, 0, 2, null)
        });
        RoleList required = new RoleList();
        required.add(new Role("members", Arrays.asList(target)));
        RoleList optional = new RoleList();
        optional.add(new Role("members", Arrays.asList(target, survivor)));
        service.createRelation("delete", "required", required);
        service.createRelation("keep", "optional", optional);
        ArrayList<String> changes = new ArrayList<>();
        service.addNotificationListener((event, data) -> {
            RelationNotification n = (RelationNotification) event;
            changes.add(n.getRelationId() + "/" + n.getType());
        }, null, null);
        server.unregisterMBean(target);
        System.out.println(immediate + "/" + service.hasRelation("delete") + "/" +
                service.getRoleCardinality("keep", "members") + "/" +
                service.findReferencingRelations(target, null, null).size() + "/" + changes.size());
        service.purgeRelations();
        service.purgeRelations();
        System.out.println(service.getAllRelationIds() + "/" + service.getRole("keep", "members") + "/" +
                service.findReferencingRelations(target, null, null).size() + "/" +
                service.findReferencingRelations(survivor, null, null).get("keep"));
        System.out.println(changes.size() + "/" +
                changes.contains("delete/" + RelationNotification.RELATION_BASIC_REMOVAL) + "/" +
                changes.contains("keep/" + RelationNotification.RELATION_BASIC_UPDATE));
        server.removeNotificationListener(delegate, watcher);
        service.removeRelation("keep");
        server.unregisterMBean(survivor);
        server.unregisterMBean(serviceName);
        System.out.println(lifecycle);
    }

    private static void writes() throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("test:type=WriteService");
        ObjectName member = new ObjectName("test:type=WriteMember");
        ObjectName missing = new ObjectName("test:type=Missing");
        RelationService service = new RelationService(true);
        RelationServiceMBean api = service;
        server.registerMBean(service, name);
        server.registerMBean(new ReportedBean(), member);
        api.createRelationType("editable", new RoleInfo[]{
            new RoleInfo("locked", "java.lang.Object", true, false),
            new RoleInfo("members", "java.lang.Object", true, true, 0, 2, null)
        });
        RoleList roles = new RoleList();
        roles.add(new Role("locked", Arrays.asList(name)));
        api.createRelation("edit", "editable", roles);
        ArrayList<String> events = new ArrayList<>();
        service.addNotificationListener((event, data) -> {
            if (!RelationNotification.RELATION_BASIC_UPDATE.equals(event.getType())) return;
            RelationNotification update = (RelationNotification) event;
            try {
                events.add(update.getSequenceNumber() + "/" + update.getRoleName() + "/" +
                        update.getOldRoleValue() + "/" + update.getNewRoleValue() + "/" +
                        api.getRole("edit", "members") + "/" +
                        api.findReferencingRelations(member, null, "members").size());
            } catch (Exception e) {
                throw new AssertionError(e);
            }
        }, null, null);
        Role input = new Role("members", Arrays.asList(member, member));
        api.setRole("edit", input);
        input.getRoleValue().clear();
        System.out.println(api.getRoleCardinality("edit", "members") + "/" +
                api.findReferencingRelations(member, null, null).get("edit"));
        try { api.setRole("edit", new Role("locked", Arrays.asList(member))); }
        catch (RoleNotFoundException e) { System.out.println(e.getMessage()); }
        try { api.setRole("edit", new Role("members", Arrays.asList(missing))); }
        catch (InvalidRoleValueException e) { System.out.println(e.getMessage()); }
        System.out.println(events.size() + "/" + api.getRole("edit", "members"));
        RoleList changes = new RoleList();
        changes.add(new Role("members", Arrays.asList(member)));
        changes.add(new Role("locked", Arrays.asList(member)));
        changes.add(new Role("unknown", Arrays.asList(name)));
        changes.add(new Role("members", Arrays.asList(member, name, member)));
        changes.add(new Role("members", Arrays.asList(name)));
        RoleResult result = api.setRoles("edit", changes);
        for (Role role : result.getRoles().asList()) System.out.println(role.getRoleValue());
        for (RoleUnresolved failure : result.getRolesUnresolved().asList()) {
            System.out.println(failure.getRoleName() + "/" + failure.getProblemType() + "/" + failure.getRoleValue());
        }
        System.out.println(events);
        System.out.println(api.getRole("edit", "members") + "/" +
                api.findReferencingRelations(member, null, null).isEmpty());

        Relation standalone = new RelationSupport("standalone", name, server, "editable", null);
        standalone.setRole(new Role("locked", Arrays.asList(name)));
        System.out.println(standalone.getRoleCardinality("locked"));
        try { standalone.setRole(new Role("locked", Arrays.asList(member))); }
        catch (RoleNotFoundException e) { System.out.println(e.getMessage()); }
        try { standalone.handleMBeanUnregistration(member, "missing"); }
        catch (RoleNotFoundException e) { System.out.println(e.getMessage()); }
        api.removeRelation("edit");
        server.unregisterMBean(member);
        server.unregisterMBean(name);
        try { standalone.setRoles(changes); }
        catch (RelationServiceNotRegisteredException e) { System.out.println(e.getClass().getName()); }
    }

    private static void basicRelations() throws Exception {
        RelationService service = new RelationService(true);
        RelationServiceMBean api = service;
        ObjectName name = new ObjectName("test:type=Relations");
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        api.createRelationType("pair", new RoleInfo[]{
                new RoleInfo("owner", "javax.management.relation.RelationServiceMBean", true, false),
                new RoleInfo("optional", "java.lang.Object", true, true, 0, 2, null)
        });
        try { api.createRelation("first", "pair", null); }
        catch (RelationServiceNotRegisteredException e) { System.out.println(e.getMessage()); }
        server.registerMBean(service, name);
        ArrayList<String> events = new ArrayList<>();
        service.addNotificationListener((event, data) -> {
            RelationNotification n = (RelationNotification) event;
            events.add(n.getType() + "/" + n.getSequenceNumber() + "/" + n.getMessage() + "/" +
                    n.getRelationTypeName() + "/" + n.getObjectName() + "/" + (n.getSource() == service) +
                    "/" + api.hasRelation(n.getRelationId()));
            if (RelationNotification.RELATION_BASIC_UPDATE.equals(n.getType())) {
                System.out.println(n.getRoleName() + "/" + n.getOldRoleValue() + "/" + n.getNewRoleValue());
            }
        }, null, null);
        try { api.createRelation("first", "pair", null); }
        catch (InvalidRoleValueException e) { System.out.println(e.getMessage()); }
        ArrayList<ObjectName> refs = new ArrayList<>();
        refs.add(name);
        RoleList unknown = new RoleList();
        unknown.add(new Role("unknown", refs));
        try { api.createRelation("first", "pair", unknown); }
        catch (RoleNotFoundException e) { System.out.println(e.getMessage()); }
        System.out.println(api.getAllRelationIds() + "/" + events.size());
        RoleList roles = new RoleList();
        roles.add(new Role("owner", refs));
        api.createRelation("first", "pair", roles);
        try { api.createRelation("first", "pair", roles); }
        catch (InvalidRelationIdException e) { System.out.println(e.getMessage()); }
        api.createRelation("second", "pair", roles);
        Role changed = new Role("optional", Arrays.asList(name, name));
        try { api.sendRoleUpdateNotification("missing", changed, refs); }
        catch (RelationNotFoundException e) { System.out.println(e.getMessage()); }
        api.sendRoleUpdateNotification("first", changed, refs);
        changed.getRoleValue().clear();
        roles.asList().get(0).getRoleValue().clear();
        api.getAllRelationIds().clear();
        api.getRole("first", "owner").clear();
        System.out.println(api.getAllRelationIds().size() + "/" + api.findRelationsOfType("pair") +
                "/" + api.getRelationTypeName("first") + "/" + api.isRelationMBean("first"));
        System.out.println(api.getRoleCardinality("first", "owner") + "/" +
                api.getRole("first", "optional") + "/" + api.getReferencedMBeans("first").get(name));
        RoleResult result = api.getRoles("first", new String[]{"owner", "missing"});
        System.out.println(result.getRoles().size() + "/" + result.getRolesUnresolved().size() +
                "/" + api.getAllRoles("first").getRoles().size());
        api.removeRelation("first");
        try { api.removeRelation("first"); }
        catch (RelationNotFoundException e) { System.out.println(e.getMessage()); }
        api.removeRelationType("pair");
        System.out.println(api.hasRelation("second") + "/" + api.getAllRelationIds());
        System.out.println(events);
        server.unregisterMBean(name);
    }

    private static void service() throws Exception {
        RelationService service = new RelationService(false);
        RelationServiceMBean api = service;
        RoleInfo owner = new RoleInfo("owner", "java.lang.Object");
        MutableType type = new MutableType("custom");
        try { api.addRelationType(type); }
        catch (InvalidRelationTypeException e) { System.out.println(e.getMessage()); }
        type.add(owner);
        api.addRelationType(type);
        try { type.add(new RoleInfo("other", "java.lang.Object")); }
        catch (RuntimeException e) { System.out.println(e.getMessage()); }
        try { api.createRelationType("custom", new RoleInfo[]{owner}); }
        catch (InvalidRelationTypeException e) { System.out.println(e.getMessage()); }
        api.createRelationType("built", new RoleInfo[]{owner});
        api.getAllRelationTypeNames().clear();
        System.out.println(api.getAllRelationTypeNames().size() + "/" +
                api.getRoleInfos("custom").size() + "/" + api.getRoleInfo("built", "owner").getName());
        try { api.removeRelationType("built"); }
        catch (RelationServiceNotRegisteredException e) { System.out.println(e.getMessage()); }
        ObjectName name = new ObjectName("test:type=RelationService");
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        server.registerMBean(service, name);
        api.isActive();
        checkRoles(api, server, name);
        System.out.println(server.getAttribute(name, "PurgeFlag"));
        server.setAttribute(name, new Attribute("PurgeFlag", true));
        System.out.println(api.getPurgeFlag());
        api.removeRelationType("built");
        try { api.getRoleInfos("built"); }
        catch (RelationTypeNotFoundException e) { System.out.println(e.getMessage()); }
        System.out.println(api.getAllRelationTypeNames());
        System.out.println(java.util.Arrays.toString(service.getNotificationInfo()[0].getNotifTypes()));
        server.unregisterMBean(name);
    }

    private static void notifications() throws Exception {
        ObjectName name = new ObjectName("test:type=Relation");
        ObjectName member = new ObjectName("test:type=Member");
        ArrayList<ObjectName> names = new ArrayList<>();
        names.add(member);
        RelationService source = new RelationService(true);
        RelationNotification removal = new RelationNotification(RelationNotification.RELATION_MBEAN_REMOVAL,
                source, 7, 101, "gone", "r1", "group", name, names);
        RelationNotification update = new RelationNotification(RelationNotification.RELATION_BASIC_UPDATE,
                name, 8, 102, "change", "r2", "group", null, "member", names, new ArrayList<ObjectName>());
        names.clear();
        removal.getMBeansToUnregister().clear();
        update.getNewRoleValue().clear();
        update.getOldRoleValue().add(member);
        for (RelationNotification n : new RelationNotification[]{removal, update}) {
            System.out.println(n.getType() + "/" + (n.getSource() == source) + "/" + n.getSequenceNumber() +
                    "/" + n.getTimeStamp() + "/" + n.getMessage() + "/" + n.getRelationId() + "/" +
                    n.getRelationTypeName() + "/" + n.getObjectName() + "/" + n.getRoleName());
            System.out.println(n.getMBeansToUnregister() + "/" + n.getNewRoleValue() + "/" + n.getOldRoleValue());
        }
        for (String kind : new String[]{RelationNotification.RELATION_BASIC_CREATION,
                RelationNotification.RELATION_MBEAN_CREATION, RelationNotification.RELATION_BASIC_REMOVAL,
                RelationNotification.RELATION_MBEAN_UPDATE, "invalid", null}) {
            try {
                RelationNotification n = new RelationNotification(kind, name, 1, 2, null, "id", "type", null, null);
                System.out.println(n.getType() + "/" + n.getMBeansToUnregister());
            } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        try { new RelationNotification(RelationNotification.RELATION_BASIC_CREATION,
                "bad", 1, 2, null, "id", "type", null, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { new RelationNotification(RelationNotification.RELATION_MBEAN_UPDATE,
                name, 1, 2, null, "id", "type", name, "r", names, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        types();
        service();
        basicRelations();
        externalRelations();
        externalFailures();
        writes();
        purge(true);
        purge(false);
        references();
        support();
        notifications();
        for (int i = -1; i < 9; i++)
            System.out.println(i + "/" + RoleStatus.isRoleStatus(i));
        ArrayList<ObjectName> names = new ArrayList<>();
        names.add(new ObjectName("beans:type=First"));
        names.add(new ObjectName("beans:type=Second"));
        Role role = new Role("members", names);
        names.clear();
        System.out.println(role);
        System.out.println(Role.roleValueToString(role.getRoleValue()));
        Role copy = (Role) role.clone();
        role.getRoleValue().clear();
        role.setRoleName("updated");
        System.out.println(copy.getRoleName() + "/" + copy.getRoleValue().size());
        System.out.println(role);
        role.setRoleValue(copy.getRoleValue());
        RoleUnresolved missing = new RoleUnresolved("missing", null, RoleStatus.NO_ROLE_WITH_NAME);
        System.out.println(missing);
        missing.setRoleName("other");
        missing.setRoleValue(role.getRoleValue());
        missing.setProblemType(RoleStatus.REF_MBEAN_NOT_REGISTERED);
        RoleUnresolved saved = (RoleUnresolved) missing.clone();
        missing.getRoleValue().clear();
        missing.setRoleValue(null);
        System.out.println(saved);
        System.out.println(saved.getRoleName() + "/" + saved.getProblemType() + "/" + missing);
        try {
            saved.setProblemType(8);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage() + "/" + saved.getProblemType());
        }
        try {
            role.setRoleValue(null);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage() + "/" + role.getRoleValue().size());
        }
        lists(role, saved);
        info(new RoleInfo("fixed", "java.lang.Object"));
        info(new RoleInfo("single", "java.lang.String", false, true));
        info(new RoleInfo(new RoleInfo("many", "java.lang.Object", true, false,
                0, RoleInfo.ROLE_CARDINALITY_INFINITY, "description")));
        try {
            new RoleInfo("x", "java.lang.Object", true, true, 2, 1, null);
        } catch (RelationException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage());
        }
        try {
            new RoleInfo("x", "java.lang.Object", true, true, -2, 1, null);
        } catch (InvalidRoleInfoException e) {
            System.out.println(e.getMessage());
        }
        System.out.println(new RoleNotFoundException("absent").getMessage());
    }
}
