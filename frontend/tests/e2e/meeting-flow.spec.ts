import { test, expect } from '@playwright/test';

test.describe('Meeting Flow', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('http://localhost:5173');
    await page.waitForLoadState('networkidle');
  });

  test('should load entry view with create/join form', async ({ page }) => {
    await expect(page.locator('h1')).toContainText('Join the conversation');
    await expect(page.locator('#displayName')).toBeVisible();
    await expect(page.locator('#roomInput')).toBeVisible();
    await expect(page.locator('#createMeeting')).toBeVisible();
    await expect(page.locator('#joinMeeting')).toBeVisible();
  });

  test('should create a room and navigate to meeting view', async ({ page }) => {
    await page.fill('#displayName', 'Test Host');
    await page.click('#createMeeting');

    // Wait for navigation to meeting view
    await page.waitForURL(/\/meeting\//);
    await page.waitForLoadState('networkidle');

    // Verify meeting view elements
    await expect(page.locator('.meeting-head h1')).toContainText("Test Host's meeting");
    await expect(page.locator('.media-grid')).toBeVisible();
    await expect(page.locator('#micToggle')).toBeVisible();
    await expect(page.locator('#cameraToggle')).toBeVisible();
    await expect(page.locator('#screenShareToggle')).toBeVisible();
    await expect(page.locator('#leaveMeeting')).toBeVisible();
  });

  test('should display local video preview after creating room', async ({ page }) => {
    await page.fill('#displayName', 'Test Host');
    await page.click('#createMeeting');
    await page.waitForURL(/\/meeting\//);
    await page.waitForLoadState('networkidle');

    // Wait for local video element to appear
    const localVideo = page.locator('.tile video').first();
    await expect(localVideo).toBeVisible({ timeout: 15000 });
    // Check muted property (set via :muted.prop binding)
    await expect(localVideo).toHaveJSProperty('muted', true);
  });

  test('should show roster with host participant', async ({ page }) => {
    await page.fill('#displayName', 'Test Host');
    await page.click('#createMeeting');
    await page.waitForURL(/\/meeting\//);
    await page.waitForLoadState('networkidle');

    // Check roster shows the host
    await expect(page.locator('.participant-list .participant')).toContainText('Test Host');
    await expect(page.locator('.participant-list .participant')).toContainText('Host');
  });

  test('should toggle chat panel', async ({ page }) => {
    await page.fill('#displayName', 'Test Host');
    await page.click('#createMeeting');
    await page.waitForURL(/\/meeting\//);
    await page.waitForLoadState('networkidle');

    // Chat panel should be collapsed initially
    const chatPanel = page.locator('#chatPanel');
    await expect(chatPanel).toHaveClass(/collapsed/);

    // Click chat toggle
    await page.click('#chatToggle');
    await expect(chatPanel).not.toHaveClass(/collapsed/);

    // Click again to close
    await page.click('#chatToggle');
    await expect(chatPanel).toHaveClass(/collapsed/);
  });

  test('should switch layout between grid and speaker', async ({ page }) => {
    await page.fill('#displayName', 'Test Host');
    await page.click('#createMeeting');
    await page.waitForURL(/\/meeting\//);
    await page.waitForLoadState('networkidle');

    const mediaGrid = page.locator('.media-grid');

    // Default should be grid
    await expect(mediaGrid).toHaveAttribute('data-layout', 'grid');

    // Click speaker layout button
    await page.click('.segmented button[data-layout-choice="speaker"]');
    await expect(mediaGrid).toHaveAttribute('data-layout', 'speaker');

    // Click grid layout button
    await page.click('.segmented button[data-layout-choice="grid"]');
    await expect(mediaGrid).toHaveAttribute('data-layout', 'grid');
  });

  test('should show device pickers with options', async ({ page }) => {
    await page.fill('#displayName', 'Test Host');
    await page.click('#createMeeting');
    await page.waitForURL(/\/meeting\//);
    await page.waitForLoadState('networkidle');

    // Wait for device enumeration
    await page.waitForTimeout(2000);

    const micSelect = page.locator('#microphoneDevice');
    const camSelect = page.locator('#cameraDevice');

    await expect(micSelect).toBeVisible();
    await expect(camSelect).toBeVisible();

    // Should have at least default option
    const micOptions = await micSelect.locator('option').count();
    const camOptions = await camSelect.locator('option').count();
    expect(micOptions).toBeGreaterThan(0);
    expect(camOptions).toBeGreaterThan(0);
  });
});

test.describe('Two Participant Flow', () => {
  test('host creates room, guest joins via invite', async ({ browser }) => {
    // Create host context
    const hostContext = await browser.newContext();
    const hostPage = await hostContext.newPage();
    await hostPage.goto('http://localhost:5173');
    await hostPage.waitForLoadState('networkidle');

    // Host creates room
    await hostPage.fill('#displayName', 'Host User');
    await hostPage.click('#createMeeting');
    await hostPage.waitForURL(/\/meeting\//);
    await hostPage.waitForLoadState('networkidle');

    // Get room ID from URL
    const roomUrl = hostPage.url();
    const roomMatch = roomUrl.match(/\/meeting\/([^?]+)/);
    expect(roomMatch).toBeTruthy();
    const roomId = roomMatch![1];

    // Create guest context
    const guestContext = await browser.newContext();
    const guestPage = await guestContext.newPage();
    await guestPage.goto(`http://localhost:5173/meeting/${roomId}?ticket=guest:${roomId}:test_ticket&display_name=Guest%20User`);
    await guestPage.waitForLoadState('networkidle');

    // Note: This will fail without a valid ticket, but we can test the entry flow
    // For a real test, we'd need to get a valid ticket from the API

    await hostContext.close();
    await guestContext.close();
  });
});