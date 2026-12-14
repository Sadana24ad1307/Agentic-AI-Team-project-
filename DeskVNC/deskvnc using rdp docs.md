# RDP Remote Desktop Access Using Ubuntu XRDP

## 1. Aim

To establish a remote desktop connection from an HP laptop to an Ubuntu Server virtual machine running on a Dell laptop using Remote Desktop Protocol (RDP).

## 2. Project Overview

Remote Desktop Protocol (RDP) allows users to access and control another computer remotely through a graphical desktop interface.

In this hands-on, Ubuntu Server was installed inside Oracle VirtualBox on a Dell laptop. XRDP was configured to accept remote desktop connections, and DeskVNC was used as the RDP client on another HP laptop.

## 3. Technologies Used

| Technology | Purpose |
|---|---|
| Oracle VirtualBox | Create and run a virtual machine |
| Ubuntu Server 24.04 LTS | Remote operating system |
| XRDP | Accept RDP connections on Ubuntu |
| XFCE | Lightweight graphical desktop environment |
| Xorg | Graphical display server |
| D-Bus | Communication between desktop applications and services |
| DeskVNC | RDP client |
| NAT Port Forwarding | Forward network traffic to the Ubuntu VM |

## 4. System Architecture

- Host machine: Dell laptop (Windows 11)
- Virtualization: Oracle VirtualBox
- Guest operating system: Ubuntu Server 24.04 LTS
- Remote client: HP laptop
- Remote desktop application: DeskVNC
- Protocol: RDP
- Host port: 3390
- Guest port: 3389

### Connection Flow

HP Laptop (DeskVNC) → Dell Laptop (VirtualBox NAT) → Ubuntu Server (XRDP) → Xorg → XFCE Desktop

## 5. Implementation Steps

### Step 1: Create Ubuntu Virtual Machine

- Installed Oracle VirtualBox.
- Created a virtual machine named `ubuntu-rdp`.
- Installed Ubuntu Server 24.04 LTS.
- Configured the network adapter using NAT.

### Step 2: Install XFCE and XRDP

Installed the required desktop and remote desktop packages.

```bash
sudo apt update
sudo apt install xfce4 xfce4-session xrdp -y
```

Configured the XFCE session:

```bash
echo xfce4-session > ~/.xsession
```

Enabled and restarted XRDP:

```bash
sudo systemctl enable xrdp
sudo systemctl restart xrdp
```

### Step 3: Install Additional Components

Installed the Xorg and D-Bus components required for the remote graphical session.

```bash
sudo apt install xfce4-session dbus-x11 xorgxrdp -y
```

### Step 4: Configure VirtualBox NAT Port Forwarding

Configured the following port forwarding rule:

- Protocol: TCP
- Host Port: 3390
- Guest Port: 3389

This forwards incoming connections on the Dell host's port 3390 to the Ubuntu VM's RDP service on port 3389.

### Step 5: Configure DeskVNC

On the HP laptop:

1. Opened DeskVNC.
2. Added a new host.
3. Selected RDP as the protocol.
4. Entered the Dell laptop's Wi-Fi IP address.
5. Entered port 3390.
6. Entered the Ubuntu username and password.
7. Selected Xorg as the session type.
8. Connected to the Ubuntu desktop.

## 6. Difficulties Faced and Troubleshooting

### Issue 1: Network Configuration

Initially, the Ubuntu VM did not receive the expected IPv4 address.

**Solution:** Configured the VirtualBox network adapter using NAT and verified the guest IP address.

### Issue 2: Authentication and Session Errors

DeskVNC initially displayed authentication and session creation errors.

**Solution:** Checked the Ubuntu username, XRDP service and session configuration.

### Issue 3: Xorg Session Error

The following error appeared:

`X server could not be started`

Another message displayed:

`Session on display 10 has finished`

**Solution:** Installed the required XFCE, Xorg and D-Bus packages, checked XRDP services and restarted the services.

### Issue 4: Verifying XRDP

Checked the XRDP Session Manager service and confirmed that it was running.

```bash
sudo systemctl status xrdp-sesman
```

## 7. Testing and Verification

After establishing the remote connection, opened the terminal from the HP laptop and executed the following commands.

**Command 1:**

```bash
hostname
```

Output:

```text
ubuntu-rdp
```

**Command 2:**

```bash
whoami
```

Output:

```text
shanju
```

Both commands confirmed that the remote session was connected to the intended Ubuntu machine and user account.

## 8. Applications of RDP

- Remote server administration.
- Remote technical support.
- Accessing computers from different locations.
- Managing virtual machines.
- Remote development and troubleshooting.
- Cloud server management.

## 9. Result

Successfully established an RDP remote desktop connection from an HP laptop to an Ubuntu Server virtual machine running on a Dell laptop using DeskVNC and XRDP.

The Ubuntu XFCE desktop was accessed remotely, and the connection was verified using terminal commands.

## 10. Conclusion

This hands-on provided practical knowledge of Remote Desktop Protocol, Linux server administration, XRDP configuration, graphical desktop environments, network configuration and troubleshooting.

It demonstrated how a computer can be accessed and controlled remotely without physically interacting with the host machine.

---

**Note:** The connection was configured for a local network demonstration. RDP access should be protected and should not be exposed directly to the public internet.